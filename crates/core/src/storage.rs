use anyhow::{ensure, Context, Result};
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

/// Only simple identifiers are accepted for version/profile directory names.
pub fn ident(value: &str) -> Result<&str> {
    ensure!(
        !value.is_empty()
            && value.len() <= 180
            && value != "."
            && value != ".."
            && !value.ends_with('.')
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c)),
        "Unsafe identifier"
    );
    let stem = value.split('.').next().unwrap_or("").to_ascii_uppercase();
    ensure!(
        !matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ),
        "Reserved identifier"
    );
    Ok(value)
}

pub fn relative_path(value: &str) -> Result<PathBuf> {
    ensure!(
        !value.is_empty() && !value.contains(['\\', ':', '\0']),
        "Unsafe relative path"
    );
    let path = Path::new(value);
    ensure!(
        path.components().all(|c| matches!(c, Component::Normal(_))),
        "Unsafe relative path"
    );
    for component in value.split('/') {
        ensure!(
            !component.is_empty()
                && component != "."
                && component != ".."
                && !component.ends_with(['.', ' ']),
            "Unsafe path component"
        );
    }
    Ok(path.to_path_buf())
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)
        .map_err(|e| e.error)
        .with_context(|| format!("Writing {}", path.display()))?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Storage {
    pub root: PathBuf,
}
impl Storage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn game_dir(&self, version: &str, separate: bool) -> Result<PathBuf> {
        if separate {
            Ok(self.root.join("games").join(ident(version)?))
        } else {
            Ok(self.root.join("shared-game"))
        }
    }
    pub fn version_dir(&self, version: &str) -> Result<PathBuf> {
        Ok(self.root.join("versions").join(ident(version)?))
    }
    pub fn open_game_dir(&self, version: &str, separate: bool) -> Result<()> {
        let path = self.game_dir(version, separate)?;
        fs::create_dir_all(&path)?;
        open::that(path).context("Could not open the system file manager")
    }
    pub fn installed(&self, version: &str) -> bool {
        self.version_dir(version)
            .is_ok_and(|p| p.join("installed.json").is_file() && p.join("client.jar").is_file())
    }
    pub fn installed_versions(&self) -> std::collections::HashSet<String> {
        fs::read_dir(self.root.join("versions"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let id = e.file_name().into_string().ok()?;
                self.installed(&id).then_some(id)
            })
            .collect()
    }
    pub fn lock(&self) -> Result<fs::File> {
        fs::create_dir_all(&self.root)?;
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.root.join(".install.lock"))?;
        fs2::FileExt::try_lock_exclusive(&file)
            .context("Another launcher is preparing Minecraft")?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_never_share_worlds() {
        let s = Storage::new("root");
        assert_ne!(
            s.game_dir("1.20.1", true).unwrap(),
            s.game_dir("1.7.3", true).unwrap()
        );
        assert_eq!(
            s.game_dir("1.20.1", false).unwrap(),
            s.game_dir("1.7.3", false).unwrap()
        );
        assert!(s.game_dir("../evil", true).is_err());
    }
    #[test]
    fn path_checks() {
        for p in ["../x", "/x", "a/../x", "a\\x", "C:/x", "a//b"] {
            assert!(relative_path(p).is_err(), "{p}");
        }
        assert!(relative_path("a/b.jar").is_ok());
    }
}
