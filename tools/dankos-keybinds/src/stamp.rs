use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stamp {
    pub version: u32,
    #[serde(default)]
    pub tiling: bool,
    #[serde(default)]
    pub binds: BTreeMap<String, String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

impl Stamp {
    pub fn key(group: &str, action: &str) -> String {
        format!("{group}::{action}")
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn owned(&self, group: &str, action: &str) -> Option<&str> {
        self.binds
            .get(&Self::key(group, action))
            .map(String::as_str)
    }

    pub fn record(&mut self, group: &str, action: &str, keys: &str) {
        self.binds
            .insert(Self::key(group, action), keys.to_string());
    }
}
