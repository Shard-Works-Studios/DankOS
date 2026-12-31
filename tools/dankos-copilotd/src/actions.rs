use crate::backend::Action;
use std::process::{Command, Stdio};

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Run,
    NeedsConfirmation,
    Refuse,
}

pub fn decide(action: &Action) -> Decision {
    let safe_kind = matches!(
        action.kind.as_str(),
        "launch_app" | "open_url" | "focus_window" | "tile_window"
    );
    match (action.tier.as_str(), safe_kind) {
        ("safe", true) => Decision::Run,
        ("safe", false) | ("confirm", _) => Decision::NeedsConfirmation,
        _ => Decision::Refuse,
    }
}

fn is_plain_id(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

pub fn run_safe(action: &Action) -> Result<(), String> {
    let spawn = |mut c: Command| {
        c.stdin(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    match action.kind.as_str() {
        "launch_app" if is_plain_id(&action.target) => {
            let mut c = Command::new("gtk-launch");
            c.arg(&action.target);
            spawn(c)
        }
        "open_url"
            if action.target.starts_with("https://") || action.target.starts_with("http://") =>
        {
            let mut c = Command::new("brave");
            c.arg(&action.target);
            spawn(c)
        }
        "focus_window" | "tile_window" => {
            Err("window actions need the KWin script bridge (next step)".into())
        }
        _ => Err(format!("refused unsafe target for {}", action.kind)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(kind: &str, tier: &str) -> Action {
        Action {
            kind: kind.into(),
            target: "x".into(),
            tier: tier.into(),
        }
    }

    #[test]
    fn tiers() {
        assert_eq!(decide(&a("launch_app", "safe")), Decision::Run);
        assert_eq!(
            decide(&a("delete_file", "safe")),
            Decision::NeedsConfirmation
        );
        assert_eq!(
            decide(&a("launch_app", "confirm")),
            Decision::NeedsConfirmation
        );
        assert_eq!(decide(&a("run_shell", "")), Decision::Refuse);
    }

    #[test]
    fn ids() {
        assert!(is_plain_id("spawn-desktop"));
        assert!(!is_plain_id("rm -rf ~"));
    }
}
