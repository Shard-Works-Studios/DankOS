use crate::check::{
    arkdep_diff_has_updates, checkupdates_has_updates, parse_aur_updates, parse_checkupdates,
    parse_flatpak_updates, Edition, PendingUpdates,
};
use crate::config::UpdateConfig;
use crate::repo::pacman_config_path;
use crate::sys::{command_exists, run_capture};

pub fn collect_pending(edition: Edition, cfg: &UpdateConfig) -> PendingUpdates {
    let mut pending = PendingUpdates {
        arch: collect_arch_updates(cfg),
        aur: if edition == Edition::Regular {
            collect_aur_updates()
        } else {
            Vec::new()
        },
        flatpak: collect_flatpak_updates(),
        image: false,
    };
    if edition == Edition::Immutable && cfg.image_stream_ready() && command_exists("arkdep") {
        pending.image = collect_image_updates();
        if pending.image {
            pending.arch.clear();
        }
    }
    pending
}

fn collect_arch_updates(cfg: &UpdateConfig) -> Vec<String> {
    if let Some(conf) = pacman_config_path(cfg) {
        if command_exists("pacman") {
            let conf_s = conf.to_string_lossy().into_owned();
            let (code, stdout, _) = run_capture("pacman", &["--config", &conf_s, "-Qu"]);
            if code == 0 && !stdout.trim().is_empty() {
                return parse_checkupdates(&stdout);
            }
        }
    }
    if command_exists("checkupdates") {
        let (code, stdout, _) = run_capture("checkupdates", &[]);
        if checkupdates_has_updates(code, &stdout) {
            return parse_checkupdates(&stdout);
        }
        if code == 2 || (code == 0 && stdout.trim().is_empty()) {
            return Vec::new();
        }
    }
    if command_exists("pacman") {
        let (code, stdout, _) = run_capture("pacman", &["-Qu"]);
        if code == 0 {
            return parse_checkupdates(&stdout);
        }
    }
    Vec::new()
}

fn collect_aur_updates() -> Vec<String> {
    if command_exists("paru") {
        let (_, stdout, _) = run_capture("paru", &["-Qua"]);
        return parse_aur_updates(&stdout);
    }
    if command_exists("yay") {
        let (_, stdout, _) = run_capture("yay", &["-Qua"]);
        return parse_aur_updates(&stdout);
    }
    Vec::new()
}

fn collect_flatpak_updates() -> Vec<String> {
    if !command_exists("flatpak") {
        return Vec::new();
    }
    let (_, stdout, _) = run_capture(
        "flatpak",
        &["remote-ls", "--updates", "--app", "--columns=application"],
    );
    parse_flatpak_updates(&stdout)
}

fn collect_image_updates() -> bool {
    let (_, stdout, _) = run_capture("arkdep", &["diff"]);
    arkdep_diff_has_updates(&stdout)
}
