//! Single-source-of-truth OS identity & branding loaded from `distro.toml`.

use crate::toml_lite::{self, Table};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistroConfig {
    pub codename: String,
    pub display_name: String,
    pub iso_label: String,
    pub tagline: String,
    pub vendor: String,
    pub version: String,
    pub default_browser: String,
    pub accent_hex: String,
    pub calamares_bootloader: String,
    pub immutable_bootloader: String,
    pub immutable_engine: String,
}

impl DistroConfig {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Self::parse(&raw)
    }

    pub fn parse(input: &str) -> Result<Self, String> {
        let doc = toml_lite::parse(input)?;
        let distro = doc.tables.get("distro").ok_or("missing [distro] table")?;
        let branding = doc
            .tables
            .get("branding")
            .ok_or("missing [branding] table")?;
        let editions = doc
            .tables
            .get("editions")
            .ok_or("missing [editions] table")?;

        let cfg = Self {
            codename: req_str(distro, "codename")?,
            display_name: req_str(distro, "display_name")?,
            iso_label: req_str(distro, "iso_label")?,
            tagline: req_str(distro, "tagline")?,
            vendor: req_str(distro, "vendor")?,
            version: req_str(distro, "version")?,
            default_browser: req_str(distro, "default_browser")?,
            accent_hex: req_str(branding, "accent_hex")?,
            calamares_bootloader: req_str(editions, "calamares_bootloader")?,
            immutable_bootloader: req_str(editions, "immutable_bootloader")?,
            immutable_engine: req_str(editions, "immutable_engine")?,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.codename.is_empty()
            || !self
                .codename
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(format!(
                "codename '{}' must be lowercase ASCII letters, digits, or hyphens",
                self.codename
            ));
        }
        if self.iso_label.is_empty()
            || self.iso_label.len() > 11
            || !self
                .iso_label
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(format!(
                "iso_label '{}' must be 1..=11 uppercase ASCII letters, digits, or underscores",
                self.iso_label
            ));
        }
        if self.display_name.to_lowercase().contains("cachyos") {
            return Err("display_name must not contain CachyOS trademark".to_string());
        }
        if !is_hex_color(&self.accent_hex) {
            return Err(format!("invalid accent_hex '{}'", self.accent_hex));
        }
        if self.default_browser.eq_ignore_ascii_case("firefox") {
            return Err("default_browser must not be firefox (Matt uses Brave)".to_string());
        }
        Ok(())
    }
}

fn req_str(table: &Table, key: &str) -> Result<String, String> {
    table
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing or empty string key '{key}'"))
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}
