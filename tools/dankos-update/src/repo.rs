use crate::config::UpdateConfig;
use crate::sys::{rooted, write_string};
use std::fs;
use std::path::PathBuf;

pub fn pacman_config_path(cfg: &UpdateConfig) -> Option<PathBuf> {
    if !cfg.dankos_repo_ready() {
        return None;
    }
    let base = rooted("/etc/pacman.conf");
    let mut text = fs::read_to_string(&base).unwrap_or_else(|_| default_pacman_conf());
    if !text.contains("[dankos]") {
        text.push_str(&format!(
            "\n[dankos]\nSigLevel = Optional TrustAll\nServer = {}\n",
            cfg.dankos_repo_url.trim()
        ));
    }
    let out = rooted("/run/dankos-update/pacman.conf");
    write_string(&out, &text).ok()?;
    Some(out)
}

fn default_pacman_conf() -> String {
    "[options]\nArchitecture = auto\nSigLevel = Required DatabaseOptional\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n".to_string()
}
