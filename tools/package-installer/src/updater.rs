use crate::model::ActionResult;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateStatus {
    pub summary: String,
    pub pending: bool,
    pub backend: String,
}

fn updater_bin() -> Option<String> {
    for candidate in [
        "/usr/bin/dankos-update",
        "/usr/local/bin/dankos-update",
        "dankos-update",
    ] {
        if candidate.contains('/') {
            if Path::new(candidate).is_file() {
                return Some(candidate.to_string());
            }
        } else if Command::new("which")
            .arg(candidate)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(candidate.to_string());
        }
    }
    None
}

pub fn detect_backend() -> String {
    match updater_bin() {
        Some(path) => {
            let help = Command::new(&path).arg("--help").output();
            if let Ok(out) = help {
                let text = String::from_utf8_lossy(&out.stdout);
                if text.contains("--apply") {
                    return format!("{path} --apply");
                }
            }
            path
        }
        None => "missing".to_string(),
    }
}

pub fn check_updates() -> UpdateStatus {
    let Some(bin) = updater_bin() else {
        return UpdateStatus {
            summary: "dankos-update is not installed.".to_string(),
            pending: false,
            backend: "missing".to_string(),
        };
    };
    let output = Command::new(&bin).arg("--check").output();
    match output {
        Ok(out) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
            .trim()
            .to_string();
            let pending = !text.to_ascii_lowercase().contains("up to date")
                && (text.to_ascii_lowercase().contains("pending")
                    || text.to_ascii_lowercase().contains("update"));
            UpdateStatus {
                summary: if text.is_empty() {
                    "No updater output.".to_string()
                } else {
                    text
                },
                pending,
                backend: detect_backend(),
            }
        }
        Err(err) => UpdateStatus {
            summary: format!("Could not run dankos-update --check: {err}"),
            pending: false,
            backend: bin,
        },
    }
}

pub fn apply_updates() -> ActionResult {
    let Some(bin) = updater_bin() else {
        return ActionResult::err(
            "Updater missing",
            "dankos-update is not installed on this system.",
        );
    };
    let help = Command::new(&bin).arg("--help").output();
    let supports_apply = help
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("--apply"))
        .unwrap_or(false);
    let mut cmd = Command::new(&bin);
    if supports_apply {
        cmd.arg("--apply");
    }
    match cmd.output() {
        Ok(out) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if out.status.success() {
                ActionResult::ok("System update finished", text.trim())
            } else {
                ActionResult::err("System update failed", text.trim())
            }
        }
        Err(err) => ActionResult::err("Could not start dankos-update", err.to_string()),
    }
}

pub fn open_updater_window() -> ActionResult {
    let Some(bin) = updater_bin() else {
        return ActionResult::err("Updater missing", "dankos-update is not installed.");
    };
    let help = Command::new(&bin).arg("--help").output();
    let supports_gui = help
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("--gui"))
        .unwrap_or(false);
    let mut cmd = Command::new(&bin);
    if supports_gui {
        cmd.arg("--gui");
    }
    match cmd.spawn() {
        Ok(_) => ActionResult::ok("Opened DankOS Updater", String::new()),
        Err(err) => ActionResult::err("Could not open DankOS Updater", err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_updater_reports_cleanly() {
        if updater_bin().is_none() {
            let status = check_updates();
            assert!(!status.pending);
            assert!(status.summary.contains("not installed"));
        }
    }
}
