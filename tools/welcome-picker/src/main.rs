use std::env;
use std::path::Path;
use std::process;
use welcome_picker::distro::DistroConfig;
use welcome_picker::manifest::ToolCatalog;
use welcome_picker::planner::InstallPlan;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  welcome-picker validate <distro.toml> <optional-tools.toml>");
        eprintln!("  welcome-picker list <optional-tools.toml>");
        eprintln!("  welcome-picker plan <optional-tools.toml> <id1> [id2 ...]");
        process::exit(2);
    }

    let result = match args[1].as_str() {
        "validate" if args.len() == 4 => cmd_validate(&args[2], &args[3]),
        "list" if args.len() == 3 => cmd_list(&args[2]),
        "plan" if args.len() >= 4 => {
            let ids: Vec<&str> = args[3..].iter().map(String::as_str).collect();
            cmd_plan(&args[2], &ids)
        }
        _ => Err("invalid arguments".to_string()),
    };

    if let Err(err) = result {
        eprintln!("error: {err}");
        process::exit(1);
    }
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
