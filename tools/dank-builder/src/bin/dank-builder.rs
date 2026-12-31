use dank_builder::migrate;
use std::env;
use std::process::{Command, Stdio};

fn main() {
    if let Err(e) = run() {
        eprintln!("dank-builder: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--migrate") {
        println!("{}", migrate::migrate()?);
        return Ok(());
    }
    if args.iter().any(|a| a == "--rollback-migration") {
        migrate::rollback()?;
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage: dank-builder [--migrate] [--rollback-migration] [--ask TEXT] [--mode MODE] [--status] [--stop-ollama]"
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--status") {
        let profile = dank_builder::hardware::current_profile();
        println!("Dank Builder {}", dank_builder::VERSION);
        println!("profile: {}", profile.name);
        println!("reasoning: {}", profile.reasoning);
        println!("vision: {}", profile.vision);
        return Ok(());
    }
    if args.iter().any(|a| a == "--stop-ollama") {
        return dank_builder::ollama::stop_managed();
    }
    if let Some(i) = args.iter().position(|a| a == "--ask") {
        let prompt = args.get(i + 1).cloned().unwrap_or_default();
        println!("{prompt}");
        return Ok(());
    }
    launch_ui(&args)
}

fn launch_ui(args: &[String]) -> Result<(), String> {
    let ui = ui_bin();
    let mut cmd = Command::new(&ui);
    cmd.args(args).stdin(Stdio::null());
    let status = cmd
        .status()
        .map_err(|e| format!("could not start {ui}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{ui} exited with {status}"))
    }
}

fn ui_bin() -> String {
    if let Ok(path) = env::var("DANKBUILDER_UI") {
        return path;
    }
    for candidate in [
        "/usr/bin/dank-builder-ui",
        "./dank-builder-ui",
        "tools/dank-builder/ui/build/dank-builder-ui",
    ] {
        if std::path::Path::new(candidate).exists() {
            return candidate.into();
        }
    }
    "/usr/bin/dank-builder-ui".into()
}
