use anyhow::{ensure, Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub version: String,
    pub ram_mib: u32,
    pub separate_dirs: bool,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            version: "latest-release".into(),
            ram_mib: 2048,
            separate_dirs: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Account {
    pub uuid: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profiles: Vec<Profile>,
    pub active_profile: usize,
    pub game_root: PathBuf,
    pub java_path: Option<PathBuf>,
    pub close_on_launch: bool,
    pub accent: String,
    pub animations: bool,
    pub language: String,
    pub accounts: Vec<Account>,
    pub active_account: Option<String>,
    /// Public OAuth application identifier, never a secret.
    pub microsoft_client_id: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profiles: vec![Profile::default()],
            active_profile: 0,
            game_root: default_root(),
            java_path: None,
            close_on_launch: false,
            accent: "#6D91FA".into(),
            animations: true,
            language: "en".into(),
            accounts: vec![],
            active_account: None,
            microsoft_client_id: String::new(),
        }
    }
}

fn dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("io", "Masato", "ClickAndPlay")
}
fn default_root() -> PathBuf {
    dirs()
        .map(|d| d.data_dir().join("minecraft"))
        .unwrap_or_else(|| PathBuf::from("click-play-data"))
}
pub fn config_path() -> PathBuf {
    dirs()
        .map(|d| d.config_dir().join("settings.json"))
        .unwrap_or_else(|| PathBuf::from("click-play-settings.json"))
}
impl Config {
    pub fn load() -> Result<Self> {
        Self::load_from(&config_path())
    }
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut cfg: Self = serde_json::from_slice(&std::fs::read(path)?)
            .context("Invalid settings file; it has not been overwritten")?;
        if cfg.profiles.is_empty() {
            cfg.profiles.push(Profile::default());
        }
        cfg.active_profile = cfg.active_profile.min(cfg.profiles.len() - 1);
        for p in &mut cfg.profiles {
            p.ram_mib = p.ram_mib.clamp(512, 65536);
        }
        if !cfg
            .accounts
            .iter()
            .any(|a| Some(&a.uuid) == cfg.active_account.as_ref())
        {
            cfg.active_account = None;
        }
        Ok(cfg)
    }
    pub fn save(&self) -> Result<()> {
        self.save_to(&config_path())
    }
    pub fn save_to(&self, path: &Path) -> Result<()> {
        ensure!(
            !self.profiles.is_empty() && self.active_profile < self.profiles.len(),
            "Invalid settings profile"
        );
        super::storage::atomic_write(path, &serde_json::to_vec_pretty(self)?)
    }
    pub fn profile(&self) -> &Profile {
        &self.profiles[self.active_profile]
    }
    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.active_profile]
    }
    pub fn account(&self) -> Option<&Account> {
        self.accounts
            .iter()
            .find(|a| Some(&a.uuid) == self.active_account.as_ref())
    }
    pub fn client_id(&self) -> String {
        if self.microsoft_client_id.trim().is_empty() {
            option_env!("CLICK_PLAY_MICROSOFT_CLIENT_ID")
                .unwrap_or("")
                .to_owned()
        } else {
            self.microsoft_client_id.trim().to_owned()
        }
    }
    pub fn add_account(&mut self, account: Account) {
        self.accounts.retain(|a| a.uuid != account.uuid);
        self.active_account = Some(account.uuid.clone());
        self.accounts.push(account);
    }
}
