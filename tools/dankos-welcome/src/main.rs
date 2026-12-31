mod gui;
mod status;

use gui::Page;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn config_dir() -> PathBuf {
    if let Ok(home) = env::var("HOME") {
        PathBuf::from(home).join(".config/dankos")
    } else {
        PathBuf::from("/tmp/dankos")
    }
}

fn welcome_done() -> bool {
    config_dir().join("welcome-done").is_file()
}

fn mark_done() {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("welcome-done"), "done\n");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--help" | "-h") => {
            println!(
                "dankos-welcome {}\n\nUsage:\n  dankos-welcome [--autostart] [--screen home|apps|gaming|system|updates|settings]\n  dankos-welcome --status\n  dankos-welcome --mark-done",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::SUCCESS
        }
        Some("--status") => {
            for item in status::collect_status() {
                println!("{}\t{}\t{}", item.id, item.health.label(), item.detail);
            }
            ExitCode::SUCCESS
        }
        Some("--mark-done") => {
            mark_done();
            ExitCode::SUCCESS
        }
        Some("--autostart") => {
            if welcome_done() {
                return ExitCode::SUCCESS;
            }
            match gui::run(Page::Home) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--screen") => {
            let page = args
                .get(1)
                .and_then(|v| Page::parse(v))
                .unwrap_or(Page::Home);
            match gui::run(page) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            }
        }
        None | Some("gui") => match gui::run(Page::Home) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
        Some(other) => {
            eprintln!("Unknown argument: {other}");
            ExitCode::FAILURE
        }
    }
}
