use crate::hardware::{current_profile, is_legacy_default};
use std::fs;
use std::path::{Path, PathBuf};

const DUPLICATE_NAMES: &[&str] = &[
    "dankos-hermes.desktop",
    "DankBot-Hermes.desktop",
    "DankBot.desktop",
    "Desktop-DankBot-Hermes.desktop",
    "dankos-dankbot.desktop",
    "dankos-dankbot-mode.desktop",
    "dankos-dankbot-setup.desktop",
    "dankos-dankbot-invite.desktop",
];

const DUPLICATE_EXECS: &[&str] = &[
    "dankos-hermes",
    "dankos-dankbot",
    "dankos-dankbot-setup",
    "dankos-dankbot-invite",
    "dankos-dankbot-route",
];

pub fn migrate() -> Result<String, String> {
    let state = crate::paths::builder_state();
    crate::paths::ensure_private_dir(&state).map_err(|e| e.to_string())?;
    let marker = state.join("migration-v1.done");
    if marker.exists() {
        return Ok("already migrated".into());
    }
    let backup = state.join("migration-backup");
    crate::paths::ensure_private_dir(&backup).map_err(|e| e.to_string())?;
    backup_user_files(&backup)?;
    merge_model_defaults()?;
    hide_duplicate_launchers(&backup)?;
    replace_user_bin_shadows(&backup)?;
    seed_hermes_config()?;
    crate::mcp::seed_schema_cache(&crate::mcp::default_servers())?;
    fs::write(&marker, b"done\n").map_err(|e| e.to_string())?;
    Ok("Dank Builder is ready".into())
}

pub fn rollback() -> Result<(), String> {
    let backup = crate::paths::builder_state().join("migration-backup");
    if !backup.exists() {
        return Ok(());
    }
    restore_tree(&backup, &crate::paths::home_dir())?;
    let marker = crate::paths::builder_state().join("migration-v1.done");
    let _ = fs::remove_file(marker);
    Ok(())
}

fn backup_user_files(backup: &Path) -> Result<(), String> {
    let home = crate::paths::home_dir();
    for rel in [
        ".config/dankos/dankbot.toml",
        ".config/dankos/voice.toml",
        ".config/dankos/copilot.toml",
        ".hermes/config.yaml",
    ] {
        let src = home.join(rel);
        if src.exists() {
            let dest = backup.join(rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(&src, dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn merge_model_defaults() -> Result<(), String> {
    let path = crate::paths::config_home().join("dankos/dankbot.toml");
    let profile = current_profile();
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(
            &path,
            format!(
                "mode = \"local\"\nmodel = \"{}\"\nrouting = \"auto\"\nmodel_auto = true\n",
                profile.vision
            ),
        )
        .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut model = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("model = ") {
            model = rest.trim().trim_matches('"').to_string();
        }
    }
    if model.is_empty() || is_legacy_default(&model) {
        let updated = if text.contains("model = ") {
            text.lines()
                .map(|line| {
                    if line.starts_with("model = ") {
                        format!("model = \"{}\"", profile.vision)
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"
        } else {
            format!("{text}model = \"{}\"\n", profile.vision)
        };
        fs::write(path, updated).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn hide_duplicate_launchers(backup: &Path) -> Result<(), String> {
    let home = crate::paths::home_dir();
    let dirs = [
        home.join(".local/share/applications"),
        home.join("Desktop"),
        home.join(".config/autostart"),
        desktop_dir(),
    ];
    let mut had_desktop_shortcut = false;
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            if is_duplicate(&path)? {
                if dir.ends_with("Desktop") || dir == desktop_dir() {
                    had_desktop_shortcut = true;
                }
                let dest = backup.join("launchers").join(path.file_name().unwrap());
                fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
                fs::rename(&path, dest).map_err(|e| e.to_string())?;
            }
        }
    }
    if had_desktop_shortcut {
        write_desktop_shortcut()?;
    }
    Ok(())
}

fn desktop_dir() -> PathBuf {
    if let Ok(out) = std::process::Command::new("xdg-user-dir")
        .arg("DESKTOP")
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !text.is_empty() {
            return PathBuf::from(text);
        }
    }
    crate::paths::home_dir().join("Desktop")
}

fn is_duplicate(path: &Path) -> Result<bool, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if DUPLICATE_NAMES.contains(&name) {
        return Ok(true);
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    Ok(DUPLICATE_EXECS.iter().any(|exec| text.contains(exec)))
}

fn write_desktop_shortcut() -> Result<(), String> {
    let dir = desktop_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(
        dir.join("dank-builder.desktop"),
        "[Desktop Entry]\nType=Application\nName=Dank Builder\nExec=/usr/bin/dank-builder\nIcon=dank-builder\nTerminal=false\n",
    )
    .map_err(|e| e.to_string())
}

fn replace_user_bin_shadows(backup: &Path) -> Result<(), String> {
    let bin = crate::paths::home_dir().join(".local/bin");
    if !bin.is_dir() {
        return Ok(());
    }
    for name in ["dankos-hermes", "dankos-dankbot", "dankos-dankbot-setup"] {
        let path = bin.join(name);
        if path.exists() {
            let dest = backup.join("bin").join(name);
            fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::rename(&path, dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn seed_hermes_config() -> Result<(), String> {
    let home = crate::paths::hermes_home();
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let path = home.join("config.yaml");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    if existing.contains("dank-builder-mcp") {
        return Ok(());
    }
    let profile = current_profile();
    let mut next = crate::hermes::merge_managed_config(&existing, &profile.reasoning);
    next.push('\n');
    next.push_str(&crate::mcp::hermes_yaml(&crate::mcp::default_servers()));
    fs::write(path, next).map_err(|e| e.to_string())
}

fn restore_tree(backup: &Path, home: &Path) -> Result<(), String> {
    for rel in [
        ".config/dankos/dankbot.toml",
        ".config/dankos/voice.toml",
        ".config/dankos/copilot.toml",
        ".hermes/config.yaml",
    ] {
        let src = backup.join(rel);
        if src.exists() {
            let dest = home.join(rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(src, dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn duplicate_desktop_name(name: &str) -> bool {
    DUPLICATE_NAMES.contains(&name)
}
