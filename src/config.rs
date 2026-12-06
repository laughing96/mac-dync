use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Deserialize)]
pub struct Config {
    pub source_dir: PathBuf,
    pub icloud_dir: PathBuf,
    #[serde(default = "default_reconcile")]
    pub reconcile_interval_secs: u64,
    #[serde(default = "default_stable")]
    pub stable_check_interval_secs: u64,
    #[serde(default = "default_debounce")]
    pub event_debounce_secs: u64,
    #[serde(default = "default_retry")]
    pub retry_delay_secs: u64,
    #[serde(default)]
    pub ignore_names: Vec<String>,
}
fn default_reconcile() -> u64 { 21600 }
fn default_stable() -> u64 { 2 }
fn default_debounce() -> u64 { 2 }
fn default_retry() -> u64 { 10 }

impl Config {
    pub fn load(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }

    pub fn validate(&self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.source_dir.is_dir() {
            return Err(format!("source_dir does not exist or is not a directory: {}", self.source_dir.display()).into());
        }
        if self.source_dir == self.icloud_dir || self.icloud_dir.starts_with(&self.source_dir) {
            return Err("icloud_dir must not be the same as or inside source_dir".into());
        }
        Ok(())
    }

    pub fn should_ignore(&self, path: &std::path::Path) -> bool {
        path.components().any(|c| {
            let name = c.as_os_str().to_string_lossy();
            self.ignore_names.iter().any(|ignored| ignored == &name)
        })
    }
}
