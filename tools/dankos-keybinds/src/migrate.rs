use crate::defaults::{discover_defaults_path, Defaults};
use crate::kconfig::{Ini, ShortcutLine};
use crate::merge::merge_shortcuts;
use crate::paths::{backup_dir, stamp_path, user_kwinrc, user_shortcuts};
use crate::stamp::Stamp;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Paths {
    pub shortcuts: std::path::PathBuf,
    pub kwinrc: std::path::PathBuf,
    pub stamp: std::path::PathBuf,
    pub backup: std::path::PathBuf,
    pub defaults: std::path::PathBuf,
}

impl Paths {
    pub fn system() -> Result<Self, String> {
        Ok(Self {
            shortcuts: user_shortcuts(),
            kwinrc: user_kwinrc(),
            stamp: stamp_path(),
            backup: backup_dir(),
            defaults: discover_defaults_path()
                .ok_or_else(|| "defaults.toml not found".to_string())?,
        })
    }
}

pub fn tiling_enabled(kwinrc: &Ini, stamp: &Stamp, defaults: &Defaults) -> bool {
    if let Some(v) = kwinrc.get("Plugins", "krohnkiteEnabled") {
        return v.eq_ignore_ascii_case("true");
    }
    if stamp.version > 0 {
        return stamp.tiling;
    }
    defaults.tiling_default
}

pub fn migrate(paths: &Paths) -> Result<crate::merge::MergeReport, String> {
    let defaults = Defaults::load(&paths.defaults)?;
    let mut shortcuts = Ini::load(&paths.shortcuts).map_err(|e| e.to_string())?;
    let mut kwinrc = Ini::load(&paths.kwinrc).map_err(|e| e.to_string())?;
    let mut stamp = Stamp::load(&paths.stamp);
    let tiling = tiling_enabled(&kwinrc, &stamp, &defaults);

    backup_if_needed(paths)?;

    let report = merge_shortcuts(&mut shortcuts, &defaults, &stamp, tiling);
    apply_kwin_defaults(&mut kwinrc, &defaults, &stamp, tiling);

    shortcuts
        .save(&paths.shortcuts)
        .map_err(|e| e.to_string())?;
    kwinrc.save(&paths.kwinrc).map_err(|e| e.to_string())?;

    stamp.version = defaults.version;
    stamp.tiling = tiling;
    stamp.conflicts = report.conflicts.clone();
    stamp.binds.clear();
    for bind in defaults.binds_for_layer(tiling) {
        if let Some(v) = shortcuts.get(&bind.group, &bind.action) {
            let active = ShortcutLine::parse(v).active;
            if crate::kconfig::keys_equal(&active, &bind.keys) {
                stamp.record(&bind.group, &bind.action, &active);
            }
        }
    }
    stamp.save(&paths.stamp)?;
    reload_kwin();
    Ok(report)
}

fn apply_kwin_defaults(kwinrc: &mut Ini, defaults: &Defaults, stamp: &Stamp, tiling: bool) {
    if kwinrc.get("Desktops", "Number").is_none() {
        kwinrc.set("Desktops", "Number", "4");
        kwinrc.set("Desktops", "Rows", "1");
    }
    let current = kwinrc.get("Plugins", "krohnkiteEnabled");
    let owned = stamp.version > 0;
    if current.is_none() {
        kwinrc.set(
            "Plugins",
            "krohnkiteEnabled",
            if defaults.tiling_default {
                "true"
            } else {
                "false"
            },
        );
    } else if owned {
        kwinrc.set(
            "Plugins",
            "krohnkiteEnabled",
            if tiling { "true" } else { "false" },
        );
    }
    if kwinrc.get("Plugins", "tileseditorEnabled").is_none() {
        kwinrc.set("Plugins", "tileseditorEnabled", "true");
    }
    if kwinrc.get("Script-krohnkite", "ignoreClass").is_none() {
        kwinrc.set(
            "Script-krohnkite",
            "ignoreClass",
            "xwaylandvideobridge,plasmashell,ksplashqml",
        );
    }
    if tiling
        && kwinrc
            .get("Script-krohnkite", "binaryTreeLayoutOrder")
            .is_none()
    {
        kwinrc.set("Script-krohnkite", "binaryTreeLayoutOrder", "1");
        kwinrc.set("Script-krohnkite", "tileLayoutOrder", "2");
    }
}

fn backup_if_needed(paths: &Paths) -> Result<(), String> {
    fs::create_dir_all(&paths.backup).map_err(|e| e.to_string())?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if paths.shortcuts.is_file() {
        let dest = paths.backup.join(format!("kglobalshortcutsrc.{ts}"));
        if !dest.exists() {
            fs::copy(&paths.shortcuts, dest).map_err(|e| e.to_string())?;
        }
    }
    if paths.kwinrc.is_file() {
        let dest = paths.backup.join(format!("kwinrc.{ts}"));
        if !dest.exists() {
            fs::copy(&paths.kwinrc, dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn reload_kwin() {
    let _ = Command::new("qdbus6")
        .args(["org.kde.KWin", "/KWin", "reconfigure"])
        .status();
    let _ = Command::new("qdbus6")
        .args([
            "org.kde.kglobalaccel",
            "/kglobalaccel",
            "org.kde.KGlobalAccel.reparseConfiguration",
        ])
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture_defaults() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../editions/calamares-iso/archiso-profile/airootfs/usr/share/dankos/keybinds/defaults.toml",
        )
    }

    #[test]
    fn migrate_writes_user_files_and_stamp() {
        let tmp =
            std::env::temp_dir().join(format!("dankos-keybinds-migrate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let paths = Paths {
            shortcuts: tmp.join("kglobalshortcutsrc"),
            kwinrc: tmp.join("kwinrc"),
            stamp: tmp.join("stamp.toml"),
            backup: tmp.join("backup"),
            defaults: fixture_defaults(),
        };
        fs::write(
            &paths.shortcuts,
            "[kwin]\nWindow Close=Meta+C,Alt+F4,Close Window\n",
        )
        .unwrap();
        fs::write(&paths.kwinrc, "[Plugins]\nkrohnkiteEnabled=false\n").unwrap();
        migrate(&paths).unwrap();
        let text = fs::read_to_string(&paths.shortcuts).unwrap();
        assert!(text.contains("Window Close=Meta+C"));
        assert!(text.contains("Meta+K"));
        let stamp = Stamp::load(&paths.stamp);
        assert_eq!(stamp.version, 2);
        assert!(!stamp.tiling);
        let _ = fs::remove_dir_all(&tmp);
    }
}
