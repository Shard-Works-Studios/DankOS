use crate::check::PendingUpdates;
use crate::config::parse_kv;
use crate::sys::{read_to_string, rooted, write_string};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateState {
    pub pre_snapshot: String,
    pub reboot_required: bool,
    pub last_result: String,
}

impl UpdateState {
    pub fn path() -> PathBuf {
        rooted("/var/lib/dankos/last-update")
    }

    pub fn load() -> Self {
        let Some(text) = read_to_string(&Self::path()) else {
            return Self::default();
        };
        let mut state = Self::default();
        for (key, value) in parse_kv(&text) {
            match key.as_str() {
                "pre_snapshot" => state.pre_snapshot = value,
                "reboot_required" => {
                    state.reboot_required = matches!(value.as_str(), "1" | "true" | "yes")
                }
                "last_result" => state.last_result = value,
                _ => {}
            }
        }
        state
    }

    pub fn save(&self) -> Result<(), String> {
        let text = format!(
            "pre_snapshot={}\nreboot_required={}\nlast_result={}\n",
            self.pre_snapshot,
            if self.reboot_required { "1" } else { "0" },
            self.last_result
        );
        write_string(&Self::path(), &text).map_err(|e| e.to_string())
    }
}

pub fn os_update_needs_reboot(pending: &PendingUpdates, immutable: bool) -> bool {
    if pending.image || (immutable && pending.arch_count() > 0) {
        return true;
    }
    pending
        .arch
        .iter()
        .chain(pending.aur.iter())
        .any(|line| package_needs_reboot(line))
}

fn package_needs_reboot(line: &str) -> bool {
    let name = line.split_whitespace().next().unwrap_or("");
    name == "linux"
        || name.starts_with("linux-")
        || name == "systemd"
        || name == "mkinitcpio"
        || name == "limine"
        || name == "nvidia-open"
        || name == "nvidia-open-dkms"
        || name.starts_with("nvidia-")
        || name == "mesa"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_and_immutable_os_updates_need_reboot() {
        let kernel = PendingUpdates {
            arch: vec!["linux 6.12.1-1 -> 6.12.2-1".into()],
            ..PendingUpdates::default()
        };
        assert!(os_update_needs_reboot(&kernel, false));
        let flatpak_only = PendingUpdates {
            flatpak: vec!["org.kde.okular".into()],
            ..PendingUpdates::default()
        };
        assert!(!os_update_needs_reboot(&flatpak_only, false));
        let immutable_os = PendingUpdates {
            arch: vec!["wolfssl 1 -> 2".into()],
            ..PendingUpdates::default()
        };
        assert!(os_update_needs_reboot(&immutable_os, true));
        assert!(!os_update_needs_reboot(&immutable_os, false));
    }
}
