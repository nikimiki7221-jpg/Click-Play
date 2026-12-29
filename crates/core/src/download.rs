use anyhow::{anyhow, ensure, Context, Result};
use sha1::Digest;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hash {
    Sha1(String),
    Sha256(String),
}
impl Hash {
    fn valid(&self) -> bool {
        let (s, n) = match self {
            Self::Sha1(s) => (s, 40),
            Self::Sha256(s) => (s, 64),
        };
        s.len() == n && s.bytes().all(|c| c.is_ascii_hexdigit())
    }
    pub fn verify(&self, path: &Path, size: Option<u64>) -> Result<bool> {
        ensure!(self.valid(), "Invalid expected checksum");
        let file = match fs::File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        if let Some(size) = size {
            if file.metadata()?.len() != size {
                return Ok(false);
            }
        }
        let mut reader = std::io::BufReader::new(file);
        let mut buf = [0; 65536];
        macro_rules! hash {
            ($alg:ty, $expected:expr) => {{
                let mut hash = <$alg>::new();
                loop {
                    let n = reader.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&buf[..n]);
                }
                Ok(format!("{:x}", hash.finalize()).eq_ignore_ascii_case($expected))
            }};
        }
        match self {
            Self::Sha1(s) => hash!(sha1::Sha1, s),
            Self::Sha256(s) => hash!(sha2::Sha256, s),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    pub hash: Hash,
    pub size: Option<u64>,
}

pub fn agent_builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(12))
        .timeout_read(Duration::from_secs(60))
        .timeout_write(Duration::from_secs(30))
        .user_agent(concat!("ClickAndPlay/", env!("CARGO_PKG_VERSION")))
}
pub fn agent() -> ureq::Agent {
    agent_builder().build()
}
pub fn https(url: &str) -> Result<()> {
    ensure!(
        url.starts_with("https://"),
        "Refusing an insecure download URL"
    );
    Ok(())
}
pub fn get_json<T: serde::de::DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Result<T> {
    https(url)?;
    let response = agent
        .get(url)
        .call()
        .map_err(|e| anyhow!("GET failed: {e}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 64 * 1024 * 1024,
        "Metadata exceeds size limit"
    );
    Ok(serde_json::from_slice(&bytes)?)
}
impl Download {
    pub fn run(&self, agent: &ureq::Agent) -> Result<()> {
        https(&self.url)?;
        if self.hash.verify(&self.path, self.size)? {
            return Ok(());
        }
        let parent = self.path.parent().context("Download has no parent")?;
        fs::create_dir_all(parent)?;
        let mut error = None;
        for attempt in 0..3 {
            let result = (|| -> Result<()> {
                let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
                let response = agent.get(&self.url).call()?;
                let limit = self
                    .size
                    .unwrap_or(2 * 1024 * 1024 * 1024)
                    .saturating_add(1);
                let bytes = std::io::copy(&mut response.into_reader().take(limit), &mut tmp)?;
                ensure!(bytes < limit, "Downloaded file exceeds declared size");
                tmp.flush()?;
                ensure!(
                    self.hash.verify(tmp.path(), self.size)?,
                    "Checksum or size mismatch"
                );
                tmp.persist(&self.path).map_err(|e| e.error)?;
                Ok(())
            })();
            match result {
                Ok(()) => return Ok(()),
                Err(e) => {
                    error = Some(e);
                    if attempt != 2 {
                        std::thread::sleep(Duration::from_millis(300 << attempt));
                    }
                }
            }
        }
        Err(error.unwrap_or_else(|| anyhow!("Download failed")))
            .with_context(|| format!("Downloading {}", self.path.display()))
    }
}

/// A bounded set of workers. Duplicate destinations are rejected or coalesced.
pub fn many(agent: &ureq::Agent, jobs: Vec<Download>, progress: crate::Progress<'_>) -> Result<()> {
    let mut unique = std::collections::BTreeMap::new();
    for job in jobs {
        if let Some(old) = unique.insert(job.path.clone(), job.clone()) {
            let old: Download = old;
            ensure!(
                old.url == job.url && old.size == job.size && old.hash == job.hash,
                "Conflicting downloads"
            );
        }
    }
    let jobs: Vec<_> = unique.into_values().collect();
    let next = AtomicUsize::new(0);
    let completed = AtomicUsize::new(0);
    let error = std::sync::Mutex::new(None);
    let count = jobs.len();
    progress(0, count as u64, "files");
    std::thread::scope(|scope| {
        for _ in 0..count.min(6) {
            scope.spawn(|| loop {
                if error.lock().unwrap().is_some() {
                    break;
                }
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(index) else {
                    break;
                };
                if let Err(e) = job.run(agent) {
                    *error.lock().unwrap() = Some(e);
                    break;
                }
                let n = completed.fetch_add(1, Ordering::Relaxed) + 1;
                progress(n as u64, count as u64, "files");
            });
        }
    });
    if let Some(e) = error.into_inner().unwrap() {
        Err(e)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrity_rejects_bad_data() {
        let t = tempfile::NamedTempFile::new().unwrap();
        fs::write(t.path(), b"abc").unwrap();
        let h = Hash::Sha1("a9993e364706816aba3e25717850c26c9cd0d89d".into());
        assert!(h.verify(t.path(), Some(3)).unwrap());
        assert!(!h.verify(t.path(), Some(4)).unwrap());
        fs::write(t.path(), b"xyz").unwrap();
        assert!(!h.verify(t.path(), Some(3)).unwrap());
    }
}
