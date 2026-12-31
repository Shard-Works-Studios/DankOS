use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct Defaults {
    pub version: u32,
    pub tiling_default: bool,
    #[serde(default)]
    pub bind: Vec<Bind>,
    #[serde(default)]
    pub steal: Vec<Steal>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Bind {
    pub group: String,
    pub action: String,
    pub keys: String,
    #[serde(default)]
    pub kde_default: String,
    pub label: String,
    pub layer: String,
    #[serde(default)]
    pub previous: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Steal {
    pub group: String,
    pub action: String,
    pub kde_default: String,
    pub remove: Vec<String>,
}

impl Defaults {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn binds_for_layer(&self, tiling: bool) -> Vec<&Bind> {
        self.bind
            .iter()
            .filter(|b| match b.layer.as_str() {
                "base" => true,
                "tile" => tiling,
                "float" => !tiling,
                _ => true,
            })
            .collect()
    }
}

pub fn discover_defaults_path() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("/usr/share/dankos/keybinds/defaults.toml"),
        PathBuf::from("usr/share/dankos/keybinds/defaults.toml"),
        PathBuf::from(
            "editions/calamares-iso/archiso-profile/airootfs/usr/share/dankos/keybinds/defaults.toml",
        ),
        PathBuf::from(
            "../../editions/calamares-iso/archiso-profile/airootfs/usr/share/dankos/keybinds/defaults.toml",
        ),
    ];
    candidates.into_iter().find(|p| p.is_file())
}
