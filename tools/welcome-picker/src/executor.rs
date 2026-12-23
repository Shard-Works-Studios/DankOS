//! Shared execution engine for DankOS Welcome & Optional Tool Picker.
//!
//! Used by both the CLI (`apply`) and the native `iced` GUI so command
//! generation, GPU-aware Ollama package selection, Brave `.desktop` shortcut
//! creation, and first-boot autostart markers live in a single clean place.

use crate::planner::InstallPlan;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Unknown,
}

impl GpuVendor {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Intel => "Intel",
            Self::Unknown => "Generic / Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    Sudo,
    Pkexec,
}

impl Elevation {
    pub fn program(self) -> &'static str {
        match self {
            Self::Sudo => "sudo",
            Self::Pkexec => "pkexec",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepKind {
    Command {
        program: String,
        args: Vec<String>,
    },
    WebAppShortcut {
        name: String,
        url: String,
        desktop_path: PathBuf,
        contents: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionStep {
    pub label: String,
    pub kind: StepKind,
}

impl ExecutionStep {
    pub fn display_command(&self) -> String {
        match &self.kind {
            StepKind::Command { program, args } => {
                if args.is_empty() {
                    program.clone()
                } else {
                    format!("{program} {}", args.join(" "))
                }
            }
            StepKind::WebAppShortcut {
                desktop_path, url, ..
            } => {
                format!("write {} (brave --app={url})", desktop_path.display())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOutcome {
    pub label: String,
    pub command: String,
    pub success: bool,
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReport {
    pub dry_run: bool,
    pub gpu: GpuVendor,
    pub steps: Vec<StepOutcome>,
    pub succeeded: bool,
}

/// Detects the primary discrete/integrated GPU vendor by scanning Linux sysfs
/// PCI display controller devices (class `0x03xxxx`).
pub fn detect_gpu_vendor() -> GpuVendor {
    let mut found_amd = false;
    let mut found_intel = false;

    if let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let class = fs::read_to_string(path.join("class")).unwrap_or_default();
            // PCI base class 0x03 = Display controller (VGA / 3D / Display)
            if !class.trim().starts_with("0x03") {
                continue;
            }
            let vendor = fs::read_to_string(path.join("vendor")).unwrap_or_default();
            match vendor.trim().to_ascii_lowercase().as_str() {
                "0x10de" => return GpuVendor::Nvidia,
                "0x1002" => found_amd = true,
                "0x8086" => found_intel = true,
                _ => {}
            }
        }
    }

    if found_amd {
        GpuVendor::Amd
    } else if found_intel {
        GpuVendor::Intel
    } else {
        GpuVendor::Unknown
    }
}

/// Returns the best Arch package name for Ollama given the detected GPU vendor.
pub fn resolve_ollama_package(gpu: GpuVendor) -> &'static str {
    match gpu {
        GpuVendor::Nvidia => "ollama-cuda",
        GpuVendor::Amd => "ollama-rocm",
        GpuVendor::Intel | GpuVendor::Unknown => "ollama",
    }
}

/// Produces a GPU-adjusted copy of `InstallPlan` (e.g. swapping `ollama` for
/// `ollama-cuda` on NVIDIA or `ollama-rocm` on AMD).
pub fn resolve_plan_for_gpu(plan: &InstallPlan, gpu: GpuVendor) -> InstallPlan {
    let mut resolved = plan.clone();
    let ollama_pkg = resolve_ollama_package(gpu);
    let mut updated = Vec::with_capacity(resolved.pacman.len());
    for pkg in &resolved.pacman {
        let mapped = if pkg == "ollama" {
            ollama_pkg.to_string()
        } else {
            pkg.clone()
        };
        if !updated.contains(&mapped) {
            updated.push(mapped);
        }
    }
    resolved.pacman = updated;
    resolved
}

/// Converts a human-readable app name into a safe XDG `.desktop` filename.
pub fn desktop_filename(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    let slug = slug.trim_end_matches('-');
    let final_slug = if slug.is_empty() { "app" } else { slug };
    format!("dankos-webapp-{final_slug}.desktop")
}

/// Renders an XDG `.desktop` file that launches a Web App in Brave.
pub fn render_brave_desktop_entry(name: &str, url: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nComment=DankOS Web App (Brave)\nExec=brave --app={url}\nIcon=web-browser\nTerminal=false\nCategories=Network;Game;\nStartupNotify=true\n"
    )
}

/// Default user XDG applications directory (`~/.local/share/applications`).
pub fn default_applications_dir() -> PathBuf {
    if let Ok(xdg_data) = env::var("XDG_DATA_HOME") {
        if !xdg_data.trim().is_empty() {
            return PathBuf::from(xdg_data).join("applications");
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("applications")
}

/// Default user DankOS config directory (`~/.config/dankos`).
pub fn default_config_dir() -> PathBuf {
    if let Ok(xdg_cfg) = env::var("XDG_CONFIG_HOME") {
        if !xdg_cfg.trim().is_empty() {
            return PathBuf::from(xdg_cfg).join("dankos");
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config").join("dankos")
}

/// Returns `true` if the user has already completed or dismissed the first-boot
/// Welcome Picker (`~/.config/dankos/welcome-done`).
pub fn is_welcome_done(config_dir: &Path) -> bool {
    config_dir.join("welcome-done").is_file()
}

/// Writes the `welcome-done` marker so autostart will not nag on future logins.
pub fn mark_welcome_done(config_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(config_dir)
        .map_err(|e| format!("failed to create {}: {e}", config_dir.display()))?;
    let marker = config_dir.join("welcome-done");
    fs::write(&marker, "completed\n")
        .map_err(|e| format!("failed to write {}: {e}", marker.display()))?;
    Ok(marker)
}

/// Builds the ordered list of concrete installation steps for an `InstallPlan`.
pub fn build_steps(
    plan: &InstallPlan,
    gpu: GpuVendor,
    elevation: Elevation,
    applications_dir: &Path,
) -> Vec<ExecutionStep> {
    let resolved = resolve_plan_for_gpu(plan, gpu);
    let mut steps = Vec::new();

    if !resolved.pacman.is_empty() {
        let mut args = vec![
            "pacman".to_string(),
            "-S".to_string(),
            "--needed".to_string(),
            "--noconfirm".to_string(),
        ];
        args.extend(resolved.pacman.iter().cloned());
        steps.push(ExecutionStep {
            label: format!("Install {} Arch package(s)", resolved.pacman.len()),
            kind: StepKind::Command {
                program: elevation.program().to_string(),
                args,
            },
        });
    }

    if !resolved.aur.is_empty() {
        let mut args = vec![
            "-S".to_string(),
            "--needed".to_string(),
            "--noconfirm".to_string(),
        ];
        args.extend(resolved.aur.iter().cloned());
        steps.push(ExecutionStep {
            label: format!("Install {} AUR package(s)", resolved.aur.len()),
            kind: StepKind::Command {
                program: "paru".to_string(),
                args,
            },
        });
    }

    if !resolved.flatpak.is_empty() {
        let mut args = vec![
            "install".to_string(),
            "-y".to_string(),
            "flathub".to_string(),
        ];
        args.extend(resolved.flatpak.iter().cloned());
        steps.push(ExecutionStep {
            label: format!("Install {} Flatpak app(s)", resolved.flatpak.len()),
            kind: StepKind::Command {
                program: "flatpak".to_string(),
                args,
            },
        });
    }

    for (name, url) in &resolved.webapps {
        let desktop_path = applications_dir.join(desktop_filename(name));
        let contents = render_brave_desktop_entry(name, url);
        steps.push(ExecutionStep {
            label: format!("Create Brave web app shortcut for {name}"),
            kind: StepKind::WebAppShortcut {
                name: name.clone(),
                url: url.clone(),
                desktop_path,
                contents,
            },
        });
    }

    steps
}

/// Executes (or dry-runs) a prepared slice of `ExecutionStep`s.
pub fn execute_steps(steps: &[ExecutionStep], gpu: GpuVendor, dry_run: bool) -> ExecutionReport {
    let mut outcomes = Vec::with_capacity(steps.len());
    let mut all_ok = true;

    for step in steps {
        let cmd_text = step.display_command();
        if dry_run {
            outcomes.push(StepOutcome {
                label: step.label.clone(),
                command: cmd_text.clone(),
                success: true,
                output: format!("[DRY RUN] {cmd_text}"),
            });
            continue;
        }

        let outcome = match &step.kind {
            StepKind::Command { program, args } => {
                match Command::new(program).args(args).output() {
                    Ok(out) => {
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        let combined = match (stdout.trim().is_empty(), stderr.trim().is_empty()) {
                            (true, true) => String::new(),
                            (false, true) => stdout.trim().to_string(),
                            (true, false) => stderr.trim().to_string(),
                            (false, false) => format!("{}\n{}", stdout.trim(), stderr.trim()),
                        };
                        StepOutcome {
                            label: step.label.clone(),
                            command: cmd_text,
                            success: out.status.success(),
                            output: combined,
                        }
                    }
                    Err(err) => StepOutcome {
                        label: step.label.clone(),
                        command: cmd_text,
                        success: false,
                        output: format!("failed to launch '{program}': {err}"),
                    },
                }
            }
            StepKind::WebAppShortcut {
                desktop_path,
                contents,
                ..
            } => {
                let write_res = desktop_path
                    .parent()
                    .map(fs::create_dir_all)
                    .transpose()
                    .and_then(|_| fs::write(desktop_path, contents));
                match write_res {
                    Ok(()) => StepOutcome {
                        label: step.label.clone(),
                        command: cmd_text,
                        success: true,
                        output: format!("Created {}", desktop_path.display()),
                    },
                    Err(err) => StepOutcome {
                        label: step.label.clone(),
                        command: cmd_text,
                        success: false,
                        output: format!("failed to write {}: {err}", desktop_path.display()),
                    },
                }
            }
        };

        if !outcome.success {
            all_ok = false;
            outcomes.push(outcome);
            break;
        }
        outcomes.push(outcome);
    }

    ExecutionReport {
        dry_run,
        gpu,
        steps: outcomes,
        succeeded: all_ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::ToolCatalog;
    use std::path::Path;

    #[test]
    fn resolves_gpu_aware_ollama_packages() {
        assert_eq!(resolve_ollama_package(GpuVendor::Nvidia), "ollama-cuda");
        assert_eq!(resolve_ollama_package(GpuVendor::Amd), "ollama-rocm");
        assert_eq!(resolve_ollama_package(GpuVendor::Intel), "ollama");
        assert_eq!(resolve_ollama_package(GpuVendor::Unknown), "ollama");

        let path = Path::new("../../packages/optional-tools.toml");
        let catalog = ToolCatalog::from_file(path).unwrap();
        let plan = InstallPlan::build(&catalog, &["steam", "ollama"]).unwrap();

        let nv_plan = resolve_plan_for_gpu(&plan, GpuVendor::Nvidia);
        assert_eq!(nv_plan.pacman, vec!["steam", "ollama-cuda"]);

        let amd_plan = resolve_plan_for_gpu(&plan, GpuVendor::Amd);
        assert_eq!(amd_plan.pacman, vec!["steam", "ollama-rocm"]);
    }

    #[test]
    fn generates_brave_desktop_shortcut() {
        assert_eq!(
            desktop_filename("Spawn (Browser Game Engine)"),
            "dankos-webapp-spawn-browser-game-engine.desktop"
        );
        let entry = render_brave_desktop_entry("Spawn", "https://spawn.co");
        assert!(entry.contains("[Desktop Entry]"));
        assert!(entry.contains("Name=Spawn"));
        assert!(entry.contains("Exec=brave --app=https://spawn.co"));
        assert!(!entry.to_ascii_lowercase().contains("firefox"));
    }

    #[test]
    fn dry_run_builds_and_reports_all_step_types() {
        let path = Path::new("../../packages/optional-tools.toml");
        let catalog = ToolCatalog::from_file(path).unwrap();
        let plan = InstallPlan::build(
            &catalog,
            &["steam", "ollama", "trenchbroom", "bottles", "spawn"],
        )
        .unwrap();

        let steps = build_steps(
            &plan,
            GpuVendor::Nvidia,
            Elevation::Sudo,
            Path::new("/tmp/dankos-test-apps"),
        );
        assert_eq!(steps.len(), 4);
        assert_eq!(
            steps[0].display_command(),
            "sudo pacman -S --needed --noconfirm steam ollama-cuda"
        );
        assert_eq!(
            steps[1].display_command(),
            "paru -S --needed --noconfirm trenchbroom-bin"
        );
        assert_eq!(
            steps[2].display_command(),
            "flatpak install -y flathub com.usebottles.bottles"
        );
        assert!(steps[3]
            .display_command()
            .contains("brave --app=https://spawn.co"));

        let report = execute_steps(&steps, GpuVendor::Nvidia, true);
        assert!(report.succeeded);
        assert!(report.dry_run);
        assert_eq!(report.steps.len(), 4);
        assert!(report
            .steps
            .iter()
            .all(|s| s.output.starts_with("[DRY RUN]")));
    }

    #[test]
    fn welcome_done_marker_roundtrips() {
        let dir = env::temp_dir().join(format!("dankos-welcome-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert!(!is_welcome_done(&dir));
        let marker = mark_welcome_done(&dir).expect("should write marker");
        assert!(marker.is_file());
        assert!(is_welcome_done(&dir));
        let _ = fs::remove_dir_all(&dir);
    }
}
