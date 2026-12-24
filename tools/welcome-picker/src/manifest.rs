//! Strongly typed optional tool catalog loaded from `packages/optional-tools.toml`.

use crate::toml_lite::{self, Table};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolCategory {
    GameDev,
    Art3d2d,
    AudioVideoStreaming,
    GamingLaunchers,
    LocalAi,
}

impl ToolCategory {
    pub fn from_key(s: &str) -> Result<Self, String> {
        match s {
            "game_dev" => Ok(Self::GameDev),
            "art_3d_2d" => Ok(Self::Art3d2d),
            "audio_video_streaming" => Ok(Self::AudioVideoStreaming),
            "gaming_launchers" => Ok(Self::GamingLaunchers),
            "local_ai" => Ok(Self::LocalAi),
            other => Err(format!("unknown category '{other}'")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GameDev => "Game Dev",
            Self::Art3d2d => "3D / 2D Art",
            Self::AudioVideoStreaming => "Audio / Video / Streaming",
            Self::GamingLaunchers => "Gaming Launchers",
            Self::LocalAi => "Local AI (Optional)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMethod {
    Pacman,
    Aur,
    Flatpak,
    AppImage,
    External,
    Planned,
}

impl InstallMethod {
    pub fn from_key(s: &str) -> Result<Self, String> {
        match s {
            "pacman" => Ok(Self::Pacman),
            "aur" => Ok(Self::Aur),
            "flatpak" => Ok(Self::Flatpak),
            "appimage" => Ok(Self::AppImage),
            "external" => Ok(Self::External),
            "planned" => Ok(Self::Planned),
            other => Err(format!("unknown install method '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Available,
    Waitlist,
    Planned,
}

impl ToolStatus {
    pub fn from_key(s: &str) -> Result<Self, String> {
        match s {
            "available" => Ok(Self::Available),
            "waitlist" => Ok(Self::Waitlist),
            "planned" => Ok(Self::Planned),
            other => Err(format!("unknown status '{other}'")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEntry {
    pub id: String,
    pub name: String,
    pub category: ToolCategory,
    pub method: InstallMethod,
    pub package: String,
    pub default_selected: bool,
    pub status: ToolStatus,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct ToolCatalog {
    pub tools: Vec<ToolEntry>,
}

impl ToolCatalog {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Self::parse(&raw)
    }

    pub fn parse(input: &str) -> Result<Self, String> {
        let doc = toml_lite::parse(input)?;
        let raw_tools = doc
            .arrays
            .get("tools")
            .ok_or("missing [[tools]] entries in manifest")?;

        let mut tools = Vec::with_capacity(raw_tools.len());
        let mut seen_ids = BTreeSet::new();

        for (i, t) in raw_tools.iter().enumerate() {
            let entry = parse_entry(t).map_err(|e| format!("tools[{i}]: {e}"))?;
            if !seen_ids.insert(entry.id.clone()) {
                return Err(format!("duplicate tool id '{}'", entry.id));
            }
            if entry.default_selected && entry.status != ToolStatus::Available {
                return Err(format!(
                    "tool '{}' is default_selected = true but status is not available",
                    entry.id
                ));
            }
            if matches!(
                entry.method,
                InstallMethod::AppImage | InstallMethod::External
            ) && !entry.package.starts_with("https://")
            {
                return Err(format!(
                    "tool '{}' uses {:?} method and must have an https:// URL",
                    entry.id, entry.method
                ));
            }
            tools.push(entry);
        }

        if tools.is_empty() {
            return Err("tool catalog cannot be empty".to_string());
        }

        Ok(Self { tools })
    }

    pub fn grouped(&self) -> BTreeMap<ToolCategory, Vec<&ToolEntry>> {
        let mut map: BTreeMap<ToolCategory, Vec<&ToolEntry>> = BTreeMap::new();
        for tool in &self.tools {
            map.entry(tool.category).or_default().push(tool);
        }
        map
    }

    pub fn find(&self, id: &str) -> Option<&ToolEntry> {
        self.tools.iter().find(|t| t.id == id)
    }
}

fn parse_entry(t: &Table) -> Result<ToolEntry, String> {
    Ok(ToolEntry {
        id: req_str(t, "id")?,
        name: req_str(t, "name")?,
        category: ToolCategory::from_key(&req_str(t, "category")?)?,
        method: InstallMethod::from_key(&req_str(t, "method")?)?,
        package: req_str(t, "package")?,
        default_selected: req_bool(t, "default_selected")?,
        status: ToolStatus::from_key(&req_str(t, "status")?)?,
        description: req_str(t, "description")?,
    })
}

fn req_str(t: &Table, key: &str) -> Result<String, String> {
    t.get(key)
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing or empty string '{key}'"))
}

fn req_bool(t: &Table, key: &str) -> Result<bool, String> {
    t.get(key)
        .and_then(|v| v.as_bool())
        .ok_or_else(|| format!("missing or non-boolean '{key}'"))
}
