use crate::actions::Action;
use rand::RngCore;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const READ_ONLY: &[&str] = &[
    "pwd",
    "ls",
    "git status",
    "git diff",
    "whoami",
    "uname",
    "date",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Risk {
    Allow,
    Confirm { reason: String, detail: String },
    Deny { reason: String },
}

#[derive(Debug, Clone)]
pub struct Approval {
    pub id: String,
    pub action_fingerprint: String,
    pub expires: Instant,
}

#[derive(Default)]
pub struct Gate {
    pending: HashMap<String, Approval>,
}

impl Gate {
    pub fn classify(&self, action: &Action) -> Risk {
        match action {
            Action::Screenshot { .. }
            | Action::LookAtScreen { .. }
            | Action::Move { .. }
            | Action::Scroll { .. }
            | Action::FocusWindow { .. }
            | Action::Volume { .. } => Risk::Allow,
            Action::RunApp { .. } => Risk::Allow,
            Action::OpenUrl { url, .. } => {
                if url.starts_with("https://") || url.starts_with("http://") {
                    Risk::Allow
                } else {
                    Risk::Deny {
                        reason: "only http and https URLs can be opened".into(),
                    }
                }
            }
            Action::Click { .. }
            | Action::Type { .. }
            | Action::Key { .. }
            | Action::Drag { .. } => Risk::Confirm {
                reason: "Dank Builder wants to control the screen.".into(),
                detail: format!("{action:?}"),
            },
            Action::DoScreenTask { goal, .. } => Risk::Confirm {
                reason: "Dank Builder wants to use the screen to complete a task.".into(),
                detail: goal.clone(),
            },
            Action::Shell { command, cwd, .. } => classify_shell(command, cwd),
        }
    }

    pub fn issue(&mut self, action: &Action) -> Approval {
        let mut bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut bytes);
        let approval = Approval {
            id: hex::encode(bytes),
            action_fingerprint: fingerprint(action),
            expires: Instant::now() + Duration::from_secs(30),
        };
        self.pending.insert(approval.id.clone(), approval.clone());
        approval
    }

    pub fn consume(&mut self, id: &str, action: &Action) -> Result<(), String> {
        let Some(approval) = self.pending.remove(id) else {
            return Err("approval is missing or already used".into());
        };
        if Instant::now() > approval.expires {
            return Err("approval expired".into());
        }
        if approval.action_fingerprint != fingerprint(action) {
            return Err("approval does not match this action".into());
        }
        Ok(())
    }

    pub fn spoken_answer(text: &str) -> Option<bool> {
        let normalized = text.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "yes" | "yes, do it" => Some(true),
            "no" => Some(false),
            _ => None,
        }
    }
}

pub fn classify_shell(command: &str, cwd: &str) -> Risk {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Risk::Deny {
            reason: "empty command".into(),
        };
    }
    if has_shell_operator(trimmed) {
        return Risk::Confirm {
            reason: "This command uses shell operators and needs confirmation.".into(),
            detail: format!("{trimmed}\nworking directory: {cwd}"),
        };
    }
    if is_read_only(trimmed) {
        return Risk::Allow;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("sudo ")
        || lower.starts_with("pkexec ")
        || lower.contains(" rm ")
        || lower.starts_with("rm ")
        || lower.contains("pacman ")
        || lower.contains("paru ")
    {
        return Risk::Confirm {
            reason: "This command can change the system and needs confirmation.".into(),
            detail: format!("{trimmed}\nworking directory: {cwd}"),
        };
    }
    Risk::Confirm {
        reason: "This command is not on the read-only allowlist.".into(),
        detail: format!("{trimmed}\nworking directory: {cwd}"),
    }
}

fn has_shell_operator(command: &str) -> bool {
    command.contains('|')
        || command.contains('&')
        || command.contains(';')
        || command.contains('>')
        || command.contains('<')
        || command.contains('`')
        || command.contains("$(")
        || command.contains('\n')
}

fn is_read_only(command: &str) -> bool {
    if READ_ONLY.contains(&command) {
        return true;
    }
    if let Some(rest) = command.strip_prefix("ls ") {
        return rest
            .split_whitespace()
            .all(|arg| !arg.starts_with('-') || matches!(arg, "-l" | "-a" | "-la" | "-al" | "-h"));
    }
    if let Some(rest) = command.strip_prefix("git diff ") {
        return rest
            .split_whitespace()
            .all(|arg| !arg.starts_with('-') || arg == "--stat");
    }
    false
}

pub fn fingerprint(action: &Action) -> String {
    serde_json::to_string(action).unwrap_or_default()
}

pub fn needs_trash_delete(command: &str) -> bool {
    let lower = command.to_ascii_lowercase();
    lower.contains("rm ") && !lower.contains("gio trash")
}
