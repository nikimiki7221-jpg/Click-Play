//! Detect a suitable Java runtime or install a verified Eclipse Temurin package.
use crate::{
    download::{self, Download, Hash},
    storage::Storage,
};
use anyhow::{anyhow, ensure, Context, Result};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn major(java: &Path) -> Result<u32> {
    let mut cmd = Command::new(java);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd.output().context("Could not run Java")?;
    ensure!(output.status.success(), "Java version check failed");
    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let version = text
        .split('"')
        .nth(1)
        .context("Unknown Java version output")?;
    parse_major(version)
}
fn parse_major(s: &str) -> Result<u32> {
    let s = s.strip_prefix("1.").unwrap_or(s);
    Ok(s.split(|c: char| !c.is_ascii_digit())
        .next()
        .context("Missing Java version")?
        .parse()?)
}
fn java_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}
fn find_java(root: &Path, depth: u8) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let direct = root.join("bin").join(java_name());
    if direct.is_file() {
        return Some(direct);
    }
    for entry in fs::read_dir(root).ok()?.flatten() {
        if entry
            .file_type()
            .is_ok_and(|t| t.is_dir() && !t.is_symlink())
        {
            if let Some(java) = find_java(&entry.path(), depth - 1) {
                return Some(java);
            }
        }
    }
    None
}

#[derive(Deserialize)]
struct Asset {
    binary: Binary,
}
#[derive(Deserialize)]
struct Binary {
    package: Package,
}
#[derive(Deserialize)]
struct Package {
    link: String,
    checksum: String,
    size: u64,
    name: String,
}

pub fn resolve(
    storage: &Storage,
    manual: Option<&Path>,
    required: u32,
    agent: &ureq::Agent,
    progress: crate::Progress<'_>,
) -> Result<PathBuf> {
    if let Some(java) = manual {
        let path = if java.is_dir() {
            java.join("bin").join(java_name())
        } else {
            java.to_path_buf()
        };
        ensure!(
            major(&path)? == required,
            "Minecraft requires Java {required}; select a matching runtime"
        );
        return Ok(path.canonicalize()?);
    }
    let runtime_dir = storage.root.join("java").join(required.to_string());
    if let Some(java) = find_java(&runtime_dir, 5) {
        if major(&java).ok() == Some(required) {
            return Ok(java.canonicalize()?);
        }
    }
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let java = PathBuf::from(home).join("bin").join(java_name());
        if major(&java).ok() == Some(required) {
            return Ok(java.canonicalize()?);
        }
    }
    let java = PathBuf::from(java_name());
    if major(&java).ok() == Some(required) {
        return Ok(java);
    }
    progress(0, 0, "java");
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "linux" => "linux",
        "macos" => "mac",
        _ => {
            return Err(anyhow!(
                "Automatic Java installation is unavailable on this OS"
            ))
        }
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "x86" => "x86",
        "aarch64" => "aarch64",
        _ => {
            return Err(anyhow!(
                "Automatic Java installation is unavailable on this architecture"
            ))
        }
    };
    let mut package = None;
    for kind in ["jre", "jdk"] {
        let url = format!("https://api.adoptium.net/v3/assets/latest/{required}/hotspot?architecture={arch}&image_type={kind}&os={os}&vendor=eclipse");
        if let Ok(assets) = download::get_json::<Vec<Asset>>(agent, &url) {
            if let Some(asset) = assets.into_iter().next() {
                package = Some(asset.binary.package);
                break;
            }
        }
    }
    let package = package.context(
        "No matching Java package; install a compatible runtime and choose it in Settings",
    )?;
    let cache = storage.root.join("java").join("downloads");
    let name = crate::storage::ident(&package.name)?;
    let archive = cache.join(name);
    Download {
        url: package.link,
        path: archive.clone(),
        hash: Hash::Sha256(package.checksum),
        size: Some(package.size),
    }
    .run(agent)?;
    fs::create_dir_all(&runtime_dir)?;
    let staging = tempfile::tempdir_in(&runtime_dir)?;
    let file = fs::File::open(&archive)?;
    if name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(file)?;
        for i in 0..zip.len() {
            let mut item = zip.by_index(i)?;
            let relative = item.enclosed_name().context("Unsafe Java archive path")?;
            ensure!(
                !item.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000),
                "Unsupported archive symlink"
            );
            let path = staging.path().join(relative);
            if item.is_dir() {
                fs::create_dir_all(&path)?;
            } else {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                std::io::copy(&mut item, &mut fs::File::create(path)?)?;
            }
        }
    } else if name.ends_with(".tar.gz") {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
        tar.set_preserve_permissions(false);
        tar.unpack(staging.path())?;
    } else {
        return Err(anyhow!("Unsupported Java archive format"));
    }
    let extracted = find_java(staging.path(), 5).context("Java executable missing from package")?;
    ensure!(
        major(&extracted)? == required,
        "Downloaded runtime has the wrong Java version"
    );
    let relative = extracted.strip_prefix(staging.path())?.to_path_buf();
    // A verified, unique installation directory prevents overwriting an existing runtime.
    let target = runtime_dir
        .join(format!("temurin-{}", std::process::id()))
        .with_extension(format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
    fs::rename(staging.path(), &target)?;
    let _ = fs::remove_file(archive);
    Ok(target.join(relative).canonicalize()?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert_eq!(parse_major("1.8.0_362").unwrap(), 8);
        assert_eq!(parse_major("21.0.3").unwrap(), 21);
        assert_eq!(parse_major("25-ea").unwrap(), 25);
    }
}
