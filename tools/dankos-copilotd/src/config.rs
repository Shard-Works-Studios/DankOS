//! Configuration: ~/.config/dankos/copilot.toml (falls back to defaults).

use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub hold_ms: u64,
    pub max_record_secs: u64,
    pub backend: Backend,
    pub lan: Endpoint,
    pub cloud: Endpoint,
    pub local: Local,
    pub gaming: Gaming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Lan,
    Cloud,
    Local,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Endpoint {
    pub url: String,
    /// File holding the bearer token (kept out of the config itself).
    pub token_file: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Local {
    pub url: String,
    /// Pause the local backend while a game / Blender / OBS is running.
    pub pause_when_busy: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gaming {
    /// Process names that count as "busy" (matched against /proc/*/comm).
    pub busy_processes: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hold_ms: 400,
            max_record_secs: 30,
            backend: Backend::Lan,
            lan: Endpoint {
                url: "http://dankbot.local:8765".into(),
                token_file: "~/.config/dankos/copilot.token".into(),
            },
            cloud: Endpoint {
                url: String::new(),
                token_file: "~/.config/dankos/copilot.token".into(),
            },
            local: Local {
                url: "http://127.0.0.1:8765".into(),
                pause_when_busy: true,
            },
            gaming: Gaming {
                busy_processes: ["gamescope", "steam", "blender", "obs"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            },
        }
    }
}

impl Default for Endpoint {
    fn default() -> Self {
        Config::default().lan
    }
}

impl Default for Local {
    fn default() -> Self {
        Config::default().local
    }
}

impl Default for Gaming {
    fn default() -> Self {
        Config::default().gaming
    }
}

pub fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(path),
    }
}

impl Config {
    pub fn default_path() -> PathBuf {
        expand_home("~/.config/dankos/copilot.toml")
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Endpoint and token file for the selected backend.
    pub fn endpoint(&self) -> (&str, &str) {
        match self.backend {
            Backend::Lan => (&self.lan.url, &self.lan.token_file),
            Backend::Cloud => (&self.cloud.url, &self.cloud.token_file),
            Backend::Local => (&self.local.url, ""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_example_config() {
        let text = include_str!("../../../docs/copilot/config.example.toml");
        let cfg: Config = toml::from_str(text).unwrap();
        assert_eq!(cfg.hold_ms, 400);
        assert_eq!(cfg.backend, Backend::Lan);
        assert!(cfg.gaming.busy_processes.contains(&"obs".to_string()));
    }

    #[test]
    fn rejects_unknown_keys() {
        assert!(toml::from_str::<Config>("hold_mss = 1").is_err());
    }
}
