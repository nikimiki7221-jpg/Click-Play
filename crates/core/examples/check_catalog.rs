//! Optional live metadata smoke check. No Minecraft assets or credentials are downloaded.
use click_play_core::{minecraft, storage::Storage, Result};
fn main() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let storage = Storage::new(dir.path());
    let live = minecraft::catalog(&storage, true)?;
    println!(
        "Official catalog: {} entries; latest release: {}; cache: {}",
        live.manifest.versions.len(),
        live.manifest.latest.release,
        live.cached
    );
    let cached = minecraft::catalog(&storage, false)?;
    assert!(cached.cached);
    assert_eq!(live.manifest.versions.len(), cached.manifest.versions.len());
    println!("Catalog cache verified.");
    Ok(())
}
