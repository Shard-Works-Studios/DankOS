//! Shared execution engine for DankOS Welcome & Optional Tool Picker.
//!
//! Used by both the CLI (`apply`) and the native `iced` GUI so command
//! generation, GPU-aware Ollama package selection, AppImage installs with
//! their `.desktop` entries, and first-boot autostart markers live in one
//! clean place.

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
    /// Runs a user-level shell script (no elevation), e.g. an AppImage install.
    Shell {
        script: String,
        args: Vec<String>,
        /// Human-readable summary shown in plan previews and logs.
        summary: String,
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
            // Show the user-facing summary instead of the full install script.
            StepKind::Shell { summary, .. } => summary.clone(),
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

/// Per-user AppImage install script. Arguments: `$1` = download URL,
/// `$2` = AppImage file name, `$3` = app id, `$4` = applications directory.
///
/// Installs the AppImage to `~/.local/bin/<file>`, writes a small launcher
/// `~/.local/bin/<id>-desktop` (runs the AppImage directly when FUSE and
/// libfuse2 are available, otherwise falls back to
/// `--appimage-extract-and-run`), and writes
/// `<applications>/<id>-desktop.desktop` so the app shows in the KDE menu.
const APPIMAGE_INSTALL_SCRIPT: &str = r#"set -eu
bin="$HOME/.local/bin"
launcher="$bin/$3-desktop"
mkdir -p "$bin" "$4"
curl -fSL -o "$bin/$2.part" "$1"
chmod +x "$bin/$2.part"
mv -f "$bin/$2.part" "$bin/$2"
printf '#!/bin/sh\nif [ -e /dev/fuse ] && [ -e /usr/lib/libfuse.so.2 ]; then\n  exec "$HOME/.local/bin/%s" "$@"\nfi\nexec "$HOME/.local/bin/%s" --appimage-extract-and-run "$@"\n' "$2" "$2" > "$launcher"
chmod +x "$launcher"
printf '[Desktop Entry]\nType=Application\nName=Spawn\nComment=Official Spawn desktop app (https://www.spawn.co/download)\nExec="%s"\nIcon=applications-games\nTerminal=false\nCategories=Game;Development;\n' "$launcher" > "$4/$3-desktop.desktop"
"#;

/// Per-user Brave web-app shortcut script. Arguments: `$1` = https URL,
/// `$2` = app id, `$3` = display name, `$4` = applications directory.
///
/// Writes `<applications>/<id>-desktop.desktop`, which opens the site as a
/// standalone app window in Brave (DankOS's default browser, never Firefox).
/// `$3` is passed as an argument, so names with spaces or `&` stay intact.
const BRAVE_SHORTCUT_SCRIPT: &str = r#"set -eu
mkdir -p "$4"
printf '[Desktop Entry]\nType=Application\nName=%s\nComment=%s (opens in Brave)\nExec=brave --app=%s\nIcon=dankos-%s\nTerminal=false\nCategories=Network;\nStartupNotify=true\n' "$3" "$3" "$1" "$2" > "$4/dankos-$2.desktop"
"#;

/// Per-user setup-script runner. Arguments: `$1` = script path, `$2` = app id.
///
/// Runs a whitelisted DankOS setup script (see `manifest::KNOWN_SETUP_SCRIPTS`)
/// as the logged-in user; the script asks for admin rights itself (pkexec)
/// only for the system package install.
const SETUP_RUN_SCRIPT: &str = r#"set -eu
if [ ! -x "$1" ]; then
  echo "setup script $1 is not installed" >&2
  exit 1
fi
exec "$1" "$2"
"#;

/// AppImage file name for a tool id (`spawn` -> `Spawn.AppImage`).
pub fn appimage_file_name(id: &str) -> String {
    let mut chars = id.chars();
    match chars.next() {
        Some(first) => format!("{}{}.AppImage", first.to_ascii_uppercase(), chars.as_str()),
        None => "App.AppImage".to_string(),
    }
}

/// Human-readable install command for an AppImage tool (plan previews).
pub fn appimage_install_command(id: &str, url: &str) -> String {
    appimage_install_command_for_file(&appimage_file_name(id), url)
}

fn appimage_install_command_for_file(file: &str, url: &str) -> String {
    format!("curl -fSL -o ~/.local/bin/{file} {url} && chmod +x ~/.local/bin/{file}")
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
            "-Sy".to_string(),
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
        steps.push(ExecutionStep {
            label: "Ensure Flathub remote is configured".to_string(),
            kind: StepKind::Command {
                program: "flatpak".to_string(),
                args: vec![
                    "remote-add".to_string(),
                    "--if-not-exists".to_string(),
                    "flathub".to_string(),
                    "https://dl.flathub.org/repo/flathub.flatpakrepo".to_string(),
                ],
            },
        });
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

    for (id, url) in &resolved.appimages {
        steps.push(ExecutionStep {
            label: format!(
                "Install AppImage {} to ~/.local/bin/{}",
                id,
                appimage_file_name(id)
            ),
            kind: StepKind::Shell {
                script: APPIMAGE_INSTALL_SCRIPT.to_string(),
                args: vec![
                    url.clone(),
                    appimage_file_name(id),
                    id.clone(),
                    applications_dir.display().to_string(),
                ],
                summary: format!(
                    "{} && write ~/.local/bin/{id}-desktop + {}/{id}-desktop.desktop",
                    appimage_install_command(id, url),
                    applications_dir.display()
                ),
            },
        });
    }

    for (id, name, url) in &resolved.webapps {
        steps.push(ExecutionStep {
            label: format!("Add {name} Brave shortcut"),
            kind: StepKind::Shell {
                script: BRAVE_SHORTCUT_SCRIPT.to_string(),
                args: vec![
                    url.clone(),
                    id.clone(),
                    name.clone(),
                    applications_dir.display().to_string(),
                ],
                summary: format!(
                    "write {}/dankos-{id}.desktop -> brave --app={url}",
                    applications_dir.display()
                ),
            },
        });
    }

    for (id, name, script) in &resolved.setups {
        let path = crate::manifest::setup_script_path(script);
        steps.push(ExecutionStep {
            label: format!("Set up {name}"),
            kind: StepKind::Shell {
                script: SETUP_RUN_SCRIPT.to_string(),
                args: vec![path.clone(), id.clone()],
                summary: format!("{path} {id}"),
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
            StepKind::Shell { script, args, .. } => {
                match Command::new("sh")
                    .arg("-c")
                    .arg(script)
                    .arg("sh")
                    .args(args)
                    .output()
                {
                    Ok(out) => {
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        let combined = format!("{}\n{}", stdout.trim(), stderr.trim())
                            .trim()
                            .to_string();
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
                        output: format!("failed to launch 'sh': {err}"),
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
    fn appimage_names_and_preview_command() {
        assert_eq!(appimage_file_name("spawn"), "Spawn.AppImage");
        let cmd = appimage_install_command(
            "spawn",
            "https://spawnfile.io/desktop/releases/Spawn-latest.AppImage",
        );
        assert!(cmd.starts_with("curl -fSL -o ~/.local/bin/Spawn.AppImage "));
        assert!(!cmd.to_ascii_lowercase().contains("brave"));
    }

    #[test]
    fn appimage_install_script_writes_launcher_and_desktop_entry() {
        let home = env::temp_dir().join(format!("dankos-appimage-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let fake_bin = home.join("fakebin");
        fs::create_dir_all(&fake_bin).unwrap();
        // Fake curl writes a stub AppImage instead of downloading.
        let curl = fake_bin.join("curl");
        fs::write(
            &curl,
            r#"#!/bin/sh
while [ $# -gt 0 ]; do [ "$1" = -o ] && out=$2; shift; done
echo stub > "$out"
"#,
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
        let apps = home.join("applications");
        let path = format!("{}:{}", fake_bin.display(), env::var("PATH").unwrap());

        let out = Command::new("sh")
            .arg("-c")
            .arg(APPIMAGE_INSTALL_SCRIPT)
            .arg("sh")
            .args([
                "https://example.invalid/Spawn-latest.AppImage",
                "Spawn.AppImage",
                "spawn",
                &apps.display().to_string(),
            ])
            .env("HOME", &home)
            .env("PATH", path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );

        let app = home.join(".local/bin/Spawn.AppImage");
        assert!(app.is_file());
        assert_ne!(fs::metadata(&app).unwrap().permissions().mode() & 0o111, 0);
        let launcher = fs::read_to_string(home.join(".local/bin/spawn-desktop")).unwrap();
        assert!(launcher.contains("--appimage-extract-and-run"));
        let entry = fs::read_to_string(apps.join("spawn-desktop.desktop")).unwrap();
        assert!(entry.contains("Name=Spawn\n"));
        assert!(entry.contains("Type=Application"));
        assert!(entry.contains("Categories=Game;Development;"));
        assert!(entry.contains(&format!(
            "Exec=\"{}\"",
            home.join(".local/bin/spawn-desktop").display()
        )));
        let _ = fs::remove_dir_all(&home);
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
        assert_eq!(steps.len(), 5);
        assert_eq!(
            steps[0].display_command(),
            "sudo pacman -Sy --needed --noconfirm steam ollama-cuda"
        );
        assert_eq!(
            steps[1].display_command(),
            "paru -S --needed --noconfirm trenchbroom-bin"
        );
        assert_eq!(
            steps[2].display_command(),
            "flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo"
        );
        assert_eq!(
            steps[3].display_command(),
            "flatpak install -y flathub com.usebottles.bottles"
        );
        assert_eq!(
            steps[4].display_command(),
            "curl -fSL -o ~/.local/bin/Spawn.AppImage https://spawnfile.io/desktop/releases/Spawn-latest.AppImage && chmod +x ~/.local/bin/Spawn.AppImage && write ~/.local/bin/spawn-desktop + /tmp/dankos-test-apps/spawn-desktop.desktop"
        );

        let report = execute_steps(&steps, GpuVendor::Nvidia, true);
        assert!(report.succeeded);
        assert!(report.dry_run);
        assert_eq!(report.steps.len(), 5);
        assert!(report
            .steps
            .iter()
            .all(|s| s.output.starts_with("[DRY RUN]")));
    }

    fn run_script(script: &str, args: &[&str], home: &Path) -> std::process::Output {
        Command::new("sh")
            .arg("-c")
            .arg(script)
            .arg("sh")
            .args(args)
            .env("HOME", home)
            .output()
            .unwrap()
    }

    #[test]
    fn brave_shortcut_script_writes_valid_desktop_entry() {
        let home = env::temp_dir().join(format!("dankos-webapp-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let apps = home.join("applications");

        let out = run_script(
            BRAVE_SHORTCUT_SCRIPT,
            &[
                "https://rumble.com",
                "rumble",
                "Rumble",
                &apps.display().to_string(),
            ],
            &home,
        );
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );

        let entry = fs::read_to_string(apps.join("dankos-rumble.desktop")).unwrap();
        assert_eq!(
            entry,
            "[Desktop Entry]\nType=Application\nName=Rumble\nComment=Rumble (opens in Brave)\nExec=brave --app=https://rumble.com\nIcon=dankos-rumble\nTerminal=false\nCategories=Network;\nStartupNotify=true\n"
        );
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn setup_steps_run_whitelisted_script_and_fail_when_missing() {
        let path = Path::new("../../packages/optional-tools.toml");
        let catalog = ToolCatalog::from_file(path).unwrap();
        let plan = InstallPlan::build(&catalog, &["hyprland-session", "x"]).unwrap();
        let apps = env::temp_dir().join("dankos-setup-test-apps");
        let steps = build_steps(&plan, GpuVendor::Unknown, Elevation::Pkexec, &apps);
        assert_eq!(steps.len(), 2);
        assert_eq!(
            steps[0].display_command(),
            format!(
                "write {}/dankos-x.desktop -> brave --app=https://x.com",
                apps.display()
            )
        );
        assert_eq!(
            steps[1].display_command(),
            "/usr/local/bin/dankos-setup-hyprland hyprland-session"
        );

        // Run the setup runner against a stub script, then against a missing one.
        let home = env::temp_dir().join(format!("dankos-setup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let stub = home.join("dankos-setup-stub");
        fs::write(&stub, "#!/bin/sh\necho setup ran for $1\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();

        let out = run_script(
            SETUP_RUN_SCRIPT,
            &[&stub.display().to_string(), "hyprland-session"],
            &home,
        );
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "setup ran for hyprland-session"
        );

        let missing = home.join("does-not-exist");
        let out = run_script(
            SETUP_RUN_SCRIPT,
            &[&missing.display().to_string(), "hyprland-session"],
            &home,
        );
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("is not installed"));
        let _ = fs::remove_dir_all(&home);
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
