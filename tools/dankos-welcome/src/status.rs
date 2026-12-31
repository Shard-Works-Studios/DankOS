use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ready,
    Missing,
    Broken,
}

impl Health {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Missing => "Missing",
            Self::Broken => "Needs attention",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckItem {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub health: Health,
    pub fix_label: Option<String>,
    pub group: String,
}

fn command_ok(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn exists_any(paths: &[&str]) -> bool {
    paths.iter().any(|p| Path::new(p).exists())
}

fn which(program: &str) -> bool {
    command_ok("which", &[program])
}

pub fn collect_status() -> Vec<CheckItem> {
    let mut items = Vec::new();

    let builder = which("dank-builder")
        || exists_any(&[
            "/usr/bin/dank-builder",
            "/usr/share/applications/dank-builder.desktop",
        ]);
    items.push(CheckItem {
        id: "dank-builder".into(),
        name: "Dank Builder".into(),
        detail: if builder {
            "Dank Builder is installed.".into()
        } else {
            "Dank Builder is not installed yet.".into()
        },
        health: if builder {
            Health::Ready
        } else {
            Health::Missing
        },
        fix_label: if builder {
            None
        } else {
            Some("Install Dank Builder".into())
        },
        group: "Apps".into(),
    });

    let grok = which("grok-bot") || exists_any(&["/usr/local/bin/grok-bot", "/usr/bin/grok-bot"]);
    items.push(CheckItem {
        id: "grok-bot".into(),
        name: "Grok Bot".into(),
        detail: if grok {
            "Grok Bot launcher is present.".into()
        } else {
            "Grok Bot is not installed.".into()
        },
        health: if grok { Health::Ready } else { Health::Missing },
        fix_label: if grok {
            None
        } else {
            Some("Install Grok Bot".into())
        },
        group: "Apps".into(),
    });

    let agents = which("dankos-copilotd")
        || exists_any(&["/usr/bin/dankos-copilotd", "/usr/local/bin/dankos-dankbot"]);
    items.push(CheckItem {
        id: "agents".into(),
        name: "Agents".into(),
        detail: if agents {
            "DankBot and agent helpers are available.".into()
        } else {
            "Agent services are not installed.".into()
        },
        health: if agents {
            Health::Ready
        } else {
            Health::Missing
        },
        fix_label: if agents {
            None
        } else {
            Some("Set up agents".into())
        },
        group: "Apps".into(),
    });

    let ollama = which("ollama");
    let models = if ollama {
        Command::new("ollama")
            .arg("list")
            .output()
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .count()
                    .saturating_sub(1)
            })
            .unwrap_or(0)
    } else {
        0
    };
    items.push(CheckItem {
        id: "ollama".into(),
        name: "Ollama models".into(),
        detail: if !ollama {
            "Ollama is not installed.".into()
        } else if models == 0 {
            "Ollama is installed, but no models are pulled.".into()
        } else {
            format!("{models} local model(s) available.")
        },
        health: if ollama && models > 0 {
            Health::Ready
        } else if ollama {
            Health::Broken
        } else {
            Health::Missing
        },
        fix_label: if ollama && models > 0 {
            None
        } else {
            Some("Install Ollama".into())
        },
        group: "Apps".into(),
    });

    let gpu = gpu_status();
    items.push(gpu);

    let updater = exists_any(&["/usr/bin/dankos-update", "/usr/local/bin/dankos-update"])
        || which("dankos-update");
    items.push(CheckItem {
        id: "updater".into(),
        name: "Updater".into(),
        detail: if updater {
            "dankos-update is installed.".into()
        } else {
            "The system updater is missing.".into()
        },
        health: if updater {
            Health::Ready
        } else {
            Health::Missing
        },
        fix_label: None,
        group: "System".into(),
    });

    let gamemode = exists_any(&[
        "/usr/local/bin/dankos-gamemode",
        "/usr/share/wayland-sessions/dankos-gamemode.desktop",
    ]) || which("steam");
    items.push(CheckItem {
        id: "gamemode".into(),
        name: "Game Mode".into(),
        detail: if gamemode {
            "Game Mode launcher is available.".into()
        } else {
            "Game Mode or Steam is missing.".into()
        },
        health: if gamemode {
            Health::Ready
        } else {
            Health::Missing
        },
        fix_label: if gamemode {
            None
        } else {
            Some("Install Steam".into())
        },
        group: "Gaming".into(),
    });

    let keybinds = exists_any(&[
        "/usr/share/dankos/keybinds.txt",
        "/etc/skel/.config/kglobalshortcutsrc",
    ]);
    items.push(CheckItem {
        id: "keybinds".into(),
        name: "Keybinds".into(),
        detail: if keybinds {
            "Shortcut cheat sheet is available.".into()
        } else {
            "Keybind cheat sheet is missing.".into()
        },
        health: if keybinds {
            Health::Ready
        } else {
            Health::Broken
        },
        fix_label: None,
        group: "System".into(),
    });

    items
}

fn gpu_status() -> CheckItem {
    let nvidia = Path::new("/proc/driver/nvidia/version").exists() || which("nvidia-smi");
    let amd = Path::new("/sys/module/amdgpu").exists();
    let intel = Path::new("/sys/module/i915").exists() || Path::new("/sys/module/xe").exists();
    let vulkan = which("vulkaninfo") || Path::new("/usr/share/vulkan/icd.d").exists();
    let ready = nvidia || amd || intel || vulkan;
    CheckItem {
        id: "gpu".into(),
        name: "GPU drivers".into(),
        detail: if nvidia {
            "NVIDIA driver is loaded.".into()
        } else if amd {
            "AMD GPU driver is loaded.".into()
        } else if intel {
            "Intel graphics driver is loaded.".into()
        } else if vulkan {
            "Vulkan ICDs are present.".into()
        } else {
            "No GPU driver stack was detected.".into()
        },
        health: if ready { Health::Ready } else { Health::Broken },
        fix_label: if ready {
            None
        } else {
            Some("Fix GPU drivers".into())
        },
        group: "System".into(),
    }
}

pub fn apply_fix(id: &str) -> Result<String, String> {
    let (program, args): (&str, &[&str]) = match id {
        "dank-builder" => ("/usr/bin/dankos-package-installer", &["gui"]),
        "grok-bot" => ("/usr/local/bin/dankos-setup-grok-bot", &[]),
        "agents" => ("/usr/local/bin/dankos-dankbot-setup", &[]),
        "ollama" => (
            "pkexec",
            &["pacman", "-S", "--needed", "--noconfirm", "ollama"],
        ),
        "gpu" => ("pkexec", &["/usr/local/bin/dankos-setup-gpu"]),
        "gamemode" => (
            "pkexec",
            &["pacman", "-S", "--needed", "--noconfirm", "steam"],
        ),
        _ => return Err(format!("No fix action for {id}")),
    };
    if id == "dank-builder" {
        Command::new(program)
            .args(args)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok("Opened Package Installer".into());
    }
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(text)
    } else {
        Err(text)
    }
}

pub fn run_update() -> Result<String, String> {
    let bin = if Path::new("/usr/bin/dankos-update").exists() {
        "/usr/bin/dankos-update"
    } else {
        "/usr/local/bin/dankos-update"
    };
    let help = Command::new(bin).arg("--help").output().ok();
    let apply = help
        .as_ref()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("--apply"))
        .unwrap_or(false);
    let mut cmd = Command::new(bin);
    if apply {
        cmd.arg("--apply");
    }
    let output = cmd.output().map_err(|e| e.to_string())?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(text)
    } else {
        Err(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_covers_required_items() {
        let items = collect_status();
        for id in [
            "dank-builder",
            "grok-bot",
            "agents",
            "ollama",
            "gpu",
            "updater",
            "gamemode",
            "keybinds",
        ] {
            assert!(items.iter().any(|item| item.id == id), "missing {id}");
        }
    }
}
