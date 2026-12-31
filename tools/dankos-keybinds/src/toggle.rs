use crate::defaults::Defaults;
use crate::kconfig::Ini;
use crate::migrate::{migrate, reload_kwin, tiling_enabled, Paths};
use crate::stamp::Stamp;

pub fn set_tiling(paths: &Paths, enabled: bool) -> Result<(), String> {
    let defaults = Defaults::load(&paths.defaults)?;
    let mut kwinrc = Ini::load(&paths.kwinrc).map_err(|e| e.to_string())?;
    kwinrc.set(
        "Plugins",
        "krohnkiteEnabled",
        if enabled { "true" } else { "false" },
    );
    kwinrc.save(&paths.kwinrc).map_err(|e| e.to_string())?;
    let mut stamp = Stamp::load(&paths.stamp);
    stamp.tiling = enabled;
    stamp.version = defaults.version;
    stamp.save(&paths.stamp)?;
    migrate(paths)?;
    reload_kwin();
    notify(enabled);
    Ok(())
}

pub fn toggle(paths: &Paths) -> Result<bool, String> {
    let defaults = Defaults::load(&paths.defaults)?;
    let kwinrc = Ini::load(&paths.kwinrc).map_err(|e| e.to_string())?;
    let stamp = Stamp::load(&paths.stamp);
    let next = !tiling_enabled(&kwinrc, &stamp, &defaults);
    set_tiling(paths, next)?;
    Ok(next)
}

fn notify(enabled: bool) {
    let state = if enabled { "on" } else { "off" };
    let _ = std::process::Command::new("notify-send")
        .args(["--app-name=DankOS", &format!("Tiling layer {state}")])
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kconfig::ShortcutLine;
    use std::fs;
    use std::path::PathBuf;

    fn fixture_defaults() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../editions/calamares-iso/archiso-profile/airootfs/usr/share/dankos/keybinds/defaults.toml",
        )
    }

    #[test]
    fn toggle_switches_tiling_and_shortcut_layer() {
        let tmp =
            std::env::temp_dir().join(format!("dankos-keybinds-toggle-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let paths = Paths {
            shortcuts: tmp.join("kglobalshortcutsrc"),
            kwinrc: tmp.join("kwinrc"),
            stamp: tmp.join("stamp.toml"),
            backup: tmp.join("backup"),
            defaults: fixture_defaults(),
        };
        set_tiling(&paths, true).unwrap();
        let kwin = Ini::load(&paths.kwinrc).unwrap();
        assert_eq!(kwin.get("Plugins", "krohnkiteEnabled"), Some("true"));
        let shortcuts = Ini::load(&paths.shortcuts).unwrap();
        assert_eq!(
            ShortcutLine::parse(shortcuts.get("kwin", "KrohnkiteFocusLeft").unwrap()).active,
            "Meta+Left"
        );
        set_tiling(&paths, false).unwrap();
        let kwin = Ini::load(&paths.kwinrc).unwrap();
        assert_eq!(kwin.get("Plugins", "krohnkiteEnabled"), Some("false"));
        let shortcuts = Ini::load(&paths.shortcuts).unwrap();
        assert_eq!(
            ShortcutLine::parse(shortcuts.get("kwin", "Switch Window Left").unwrap()).active,
            "Meta+Left"
        );
        let krohnkite = shortcuts
            .get("kwin", "KrohnkiteFocusLeft")
            .map(ShortcutLine::parse);
        assert!(krohnkite.is_none() || krohnkite.unwrap().active == "none");
        let _ = fs::remove_dir_all(&tmp);
    }
}
