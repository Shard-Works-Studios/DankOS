use crate::check::Edition;
use crate::sys::{read_to_string, rooted};

pub fn detect_edition(argv0: &str, forced: Option<Edition>) -> Edition {
    if let Some(edition) = forced {
        return edition;
    }
    if argv0.contains("immutable") {
        return Edition::Immutable;
    }
    if let Some(text) = read_to_string(&rooted("/etc/dankos/immutable.conf")) {
        if text.lines().any(|line| {
            let line = line.trim();
            line == "DANKOS_EDITION=immutable" || line == "DANKOS_EDITION=\"immutable\""
        }) {
            return Edition::Immutable;
        }
    }
    if let Some(text) = read_to_string(&rooted("/etc/os-release")) {
        if text
            .lines()
            .any(|line| line.trim() == "VARIANT_ID=immutable")
        {
            return Edition::Immutable;
        }
    }
    Edition::Regular
}

pub fn parse_edition_flag(value: &str) -> Option<Edition> {
    match value {
        "regular" | "calamares" => Some(Edition::Regular),
        "immutable" => Some(Edition::Immutable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv0_selects_immutable() {
        assert_eq!(
            detect_edition("/usr/local/bin/dankos-immutable-update", None),
            Edition::Immutable
        );
    }

    #[test]
    fn forced_edition_wins() {
        assert_eq!(
            detect_edition("dankos-immutable-update", Some(Edition::Regular)),
            Edition::Regular
        );
    }

    #[test]
    fn parse_edition_flag_values() {
        assert_eq!(parse_edition_flag("immutable"), Some(Edition::Immutable));
        assert_eq!(parse_edition_flag("regular"), Some(Edition::Regular));
        assert_eq!(parse_edition_flag("cinnamon"), None);
    }
}
