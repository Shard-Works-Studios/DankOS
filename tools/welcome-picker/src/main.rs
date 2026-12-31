use std::env;
use std::path::{Path, PathBuf};
use std::process;
use welcome_picker::distro::DistroConfig;
use welcome_picker::executor::{self, Elevation};
use welcome_picker::manifest::ToolCatalog;
use welcome_picker::planner::InstallPlan;

fn main() {
    let args: Vec<String> = env::args().collect();

    // When compiled with `--features gui` and launched with no arguments (or `--autostart`),
    // open the native Wayland/X11 Welcome & Tool Picker window directly.
    if args.len() == 2 && args[1] == "shortcuts" {
        let status = std::process::Command::new("/usr/local/bin/dankos-keybinds")
            .arg("overlay")
            .status()
            .or_else(|_| {
                std::process::Command::new("dankos-keybinds")
                    .arg("overlay")
                    .status()
            });
        match status {
            Ok(s) if s.success() => return,
            Ok(s) => process::exit(s.code().unwrap_or(1)),
            Err(err) => {
                eprintln!("error: could not launch dankos-keybinds overlay: {err}");
                process::exit(1);
            }
        }
    }

    if args.len() == 1 || (args.len() == 2 && args[1] == "--autostart") {
        let is_autostart = args.len() == 2 && args[1] == "--autostart";
        if is_autostart && executor::is_welcome_done(&executor::default_config_dir()) {
            return;
        }
        if let Err(err) = cmd_gui(None, None) {
            eprintln!("error: {err}");
            print_usage();
            process::exit(1);
        }
        return;
    }

    let result = match args[1].as_str() {
        "gui" if args.len() == 2 => cmd_gui(None, None),
        "gui" if args.len() == 4 => cmd_gui(Some(&args[2]), Some(&args[3])),
        "validate" if args.len() == 4 => cmd_validate(&args[2], &args[3]),
        "list" if args.len() == 3 => cmd_list(&args[2]),
        "plan" if args.len() >= 4 => {
            let ids: Vec<&str> = args[3..].iter().map(String::as_str).collect();
            cmd_plan(&args[2], &ids)
        }
        "apply" if args.len() >= 4 => cmd_apply(&args[2..]),
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        _ => {
            print_usage();
            Err("invalid arguments".to_string())
        }
    };

    if let Err(err) = result {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  welcome-picker gui [distro.toml optional-tools.toml]");
    eprintln!("  welcome-picker --autostart");
    eprintln!("  welcome-picker shortcuts");
    eprintln!("  welcome-picker validate <distro.toml> <optional-tools.toml>");
    eprintln!("  welcome-picker list <optional-tools.toml>");
    eprintln!("  welcome-picker plan <optional-tools.toml> <id1> [id2 ...]");
    eprintln!("  welcome-picker apply [--dry-run] <optional-tools.toml> <id1> [id2 ...]");
}

fn discover_default_paths() -> Option<(PathBuf, PathBuf)> {
    let candidates = [
        (
            PathBuf::from("/usr/share/dankos/distro.toml"),
            PathBuf::from("/usr/share/dankos/optional-tools.toml"),
        ),
        (
            PathBuf::from("./distro.toml"),
            PathBuf::from("./packages/optional-tools.toml"),
        ),
        (
            PathBuf::from("../../distro.toml"),
            PathBuf::from("../../packages/optional-tools.toml"),
        ),
    ];
    candidates
        .into_iter()
        .find(|(d, t)| d.is_file() && t.is_file())
}

#[cfg(feature = "gui")]
fn cmd_gui(distro_path: Option<&str>, tools_path: Option<&str>) -> Result<(), String> {
    let (d_path, t_path) = match (distro_path, tools_path) {
        (Some(d), Some(t)) => (PathBuf::from(d), PathBuf::from(t)),
        _ => discover_default_paths().ok_or_else(|| {
            "could not locate distro.toml and optional-tools.toml (pass paths explicitly)"
                .to_string()
        })?,
    };
    let distro = DistroConfig::from_file(&d_path)?;
    let catalog = ToolCatalog::from_file(&t_path)?;
    welcome_picker::gui::run(distro, catalog)
}

#[cfg(not(feature = "gui"))]
fn cmd_gui(_distro_path: Option<&str>, _tools_path: Option<&str>) -> Result<(), String> {
    let _ = discover_default_paths();
    Err("GUI support is not enabled in this build. Rebuild with `--features gui`.".to_string())
}

fn cmd_validate(distro_path: &str, tools_path: &str) -> Result<(), String> {
    let distro = DistroConfig::from_file(Path::new(distro_path))?;
    let catalog = ToolCatalog::from_file(Path::new(tools_path))?;
    println!(
        "OK: {} ({}) v{} | {} optional tools across {} categories",
        distro.display_name,
        distro.codename,
        distro.version,
        catalog.tools.len(),
        catalog.grouped().len()
    );
    Ok(())
}

fn cmd_list(tools_path: &str) -> Result<(), String> {
    let catalog = ToolCatalog::from_file(Path::new(tools_path))?;
    for (cat, tools) in catalog.grouped() {
        println!("[{}]", cat.label());
        for t in tools {
            let mark = if t.default_selected { "*" } else { " " };
            println!(
                "  [{mark}] {:<20} ({:?}, {:?}) - {}",
                t.id, t.method, t.status, t.name
            );
        }
    }
    Ok(())
}

fn cmd_plan(tools_path: &str, ids: &[&str]) -> Result<(), String> {
    let catalog = ToolCatalog::from_file(Path::new(tools_path))?;
    let plan = InstallPlan::build(&catalog, ids)?;
    for cmd in plan.render_commands() {
        println!("{cmd}");
    }
    for note in &plan.skipped_notices {
        println!("NOTE (skipped): {note}");
    }
    Ok(())
}

fn cmd_apply(rest: &[String]) -> Result<(), String> {
    let (dry_run, slice) = if rest.first().map(String::as_str) == Some("--dry-run") {
        (true, &rest[1..])
    } else {
        (false, rest)
    };

    if slice.len() < 2 {
        return Err(
            "usage: welcome-picker apply [--dry-run] <optional-tools.toml> <id1> [id2 ...]"
                .to_string(),
        );
    }

    let tools_path = &slice[0];
    let ids: Vec<&str> = slice[1..].iter().map(String::as_str).collect();
    let catalog = ToolCatalog::from_file(Path::new(tools_path))?;
    let plan = InstallPlan::build(&catalog, &ids)?;
    let gpu = executor::detect_gpu_vendor();
    let apps_dir = executor::default_applications_dir();
    let steps = executor::build_steps(&plan, gpu, Elevation::Sudo, &apps_dir);

    for note in &plan.skipped_notices {
        println!("NOTE (skipped): {note}");
    }

    if steps.is_empty() {
        println!("Nothing to install.");
        return Ok(());
    }

    let report = executor::execute_steps(&steps, gpu, dry_run);
    println!("Detected GPU: {}", report.gpu.label());
    for step in &report.steps {
        let tag = if step.success { "OK" } else { "ERR" };
        println!("[{tag}] {}: {}", step.label, step.command);
        if !step.output.is_empty() {
            println!("      {}", step.output);
        }
    }

    if !report.succeeded {
        return Err("one or more installation steps failed".to_string());
    }
    Ok(())
}
