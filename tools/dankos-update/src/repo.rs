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
    text = strip_dankos_repo(&text);
    text.push_str(&format!(
        "\n[dankos]\nSigLevel = Required\nServer = {}\n",
        cfg.dankos_repo_url.trim()
    ));
    let out = rooted("/run/dankos-update/pacman.conf");
    write_string(&out, &text).ok()?;
    Some(out)
}

fn strip_dankos_repo(text: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "[dankos]" {
            skip = true;
            continue;
        }
        if skip && trimmed.starts_with('[') {
            skip = false;
        }
        if !skip {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn default_pacman_conf() -> String {
    "[options]\nArchitecture = auto\nSigLevel = Required DatabaseOptional\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dankos_repo_requires_signatures() {
        let dir = std::env::temp_dir().join(format!("dankos-repo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("etc")).unwrap();
        fs::write(dir.join("etc/pacman.conf"), default_pacman_conf()).unwrap();
        std::env::set_var("DANKOS_UPDATE_PREFIX", &dir);
        let cfg = UpdateConfig::default();
        let path = pacman_config_path(&cfg).expect("config");
        let text = fs::read_to_string(path).unwrap();
        std::env::remove_var("DANKOS_UPDATE_PREFIX");
        let _ = fs::remove_dir_all(&dir);
        assert!(text.contains("[dankos]"));
        assert!(text.contains("SigLevel = Required"));
        assert!(!text.contains("TrustAll"));
    }
}
