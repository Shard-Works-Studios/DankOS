use crate::model::PackageSource;
use std::env;
use std::fs;
use std::path::Path;

pub const DEFAULT_IMMUTABLE_CONF: &str = "/etc/dankos/immutable.conf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Regular,
    Immutable,
}

impl Edition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Regular => "Regular (Edition A)",
            Self::Immutable => "Immutable (Edition B)",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Immutable => "immutable",
        }
    }

    pub fn allows_install(self, source: PackageSource) -> bool {
        match self {
            Self::Regular => true,
            Self::Immutable => matches!(source, PackageSource::Flatpak | PackageSource::AppImage),
        }
    }

    pub fn allows_remove(self, source: PackageSource) -> bool {
        self.allows_install(source)
    }

    pub fn allowed_sources(self) -> &'static [PackageSource] {
        match self {
            Self::Regular => &[
                PackageSource::Arch,
                PackageSource::Aur,
                PackageSource::Flatpak,
                PackageSource::AppImage,
            ],
            Self::Immutable => &[PackageSource::Flatpak, PackageSource::AppImage],
        }
    }
}

pub fn detect_edition() -> Edition {
    let conf_path = env::var("DANKOS_IMMUTABLE_CONF")
        .unwrap_or_else(|_| DEFAULT_IMMUTABLE_CONF.to_string());
    detect_edition_from_path(Path::new(&conf_path))
}

pub fn detect_edition_from_path(path: &Path) -> Edition {
    match fs::read_to_string(path) {
        Ok(contents) => parse_edition_config(&contents),
        Err(_) => Edition::Regular,
    }
}

pub fn parse_edition_config(contents: &str) -> Edition {
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(value) = line.strip_prefix("DANKOS_EDITION=") {
            let unquoted = value.trim().trim_matches('"').trim_matches('\'');
            if unquoted.eq_ignore_ascii_case("immutable") {
                return Edition::Immutable;
            }
            if unquoted.eq_ignore_ascii_case("regular") {
                return Edition::Regular;
            }
        }
    }
    Edition::Regular
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_immutable_quoted_and_unquoted() {
        assert_eq!(
            parse_edition_config("DANKOS_EDITION=\"immutable\"\nDANKOS_IMMUTABLE_STREAM=\"amd\"\n"),
            Edition::Immutable
        );
        assert_eq!(
            parse_edition_config("DANKOS_EDITION=immutable"),
            Edition::Immutable
        );
    }

    #[test]
    fn defaults_to_regular() {
        assert_eq!(parse_edition_config(""), Edition::Regular);
        assert_eq!(
            parse_edition_config("DANKOS_EDITION=\"regular\""),
            Edition::Regular
        );
        assert_eq!(
            detect_edition_from_path(Path::new("/nonexistent/dankos/immutable.conf")),
            Edition::Regular
        );
    }

    #[test]
    fn enforces_source_permissions() {
        assert!(Edition::Regular.allows_install(PackageSource::Arch));
        assert!(Edition::Regular.allows_install(PackageSource::Aur));
        assert!(Edition::Regular.allows_install(PackageSource::Flatpak));
        assert!(Edition::Regular.allows_install(PackageSource::AppImage));

        assert!(!Edition::Immutable.allows_install(PackageSource::Arch));
        assert!(!Edition::Immutable.allows_install(PackageSource::Aur));
        assert!(Edition::Immutable.allows_install(PackageSource::Flatpak));
        assert!(Edition::Immutable.allows_install(PackageSource::AppImage));
    }
}
