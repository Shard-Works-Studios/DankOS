use std::env;
use std::path::PathBuf;

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_dir() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"))
}

pub fn user_shortcuts() -> PathBuf {
    config_dir().join("kglobalshortcutsrc")
}

pub fn user_kwinrc() -> PathBuf {
    config_dir().join("kwinrc")
}

pub fn stamp_path() -> PathBuf {
    config_dir().join("dankos/keybinds.toml")
}

pub fn backup_dir() -> PathBuf {
    config_dir().join("dankos/keybinds-backup")
}
