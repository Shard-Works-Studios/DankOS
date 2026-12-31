use dankos_package_installer::{appimage, edition, gui};
use std::env;
use std::path::Path;
use std::process::ExitCode;

fn print_help() {
    println!(
        "dankos-package-installer {}
DankOS native Rust two-tab package installer (Arch, AUR, Flatpak, AppImage)

USAGE:
    dankos-package-installer [OPTIONS]

OPTIONS:
    --help, -h                     Show this help message
    --version, -V                  Show version information
    --check-edition                Print detected DankOS edition and allowed sources
    --install-appimage <PATH>      Integrate a local .AppImage into ~/Applications and menu
    --open-appimage <PATH>         Launch GUI focused on integrating the given .AppImage
    --screen <NAME>                Open a named page: discover, browse, installed, updates, dankos, arch, aur, flatpak, appimage, settings
    gui                            Launch the native Wayland/X11 GUI (default)",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let detected = edition::detect_edition();

    match args.first().map(String::as_str) {
        Some("--help" | "-h") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("dankos-package-installer {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("--check-edition") => {
            let sources: Vec<&str> = detected
                .allowed_sources()
                .iter()
                .map(|s| s.label())
                .collect();
            println!("edition={}", detected.slug());
            println!("label={}", detected.label());
            println!("allowed_sources={}", sources.join(","));
            ExitCode::SUCCESS
        }
        Some("--install-appimage") => {
            let Some(path) = args.get(1) else {
                eprintln!("Missing path after --install-appimage");
                return ExitCode::FAILURE;
            };
            let result = appimage::install_appimage(Path::new(path));
            if result.success {
                println!("{}", result.summary);
                if !result.output.is_empty() {
                    println!("{}", result.output);
                }
                ExitCode::SUCCESS
            } else {
                eprintln!("{}: {}", result.summary, result.output);
                ExitCode::FAILURE
            }
        }
        Some("--open-appimage") => {
            let path = args.get(1).cloned();
            match gui::run(detected, path) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("GUI error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--screen") => {
            let page = args
                .get(1)
                .and_then(|value| gui::Page::parse(value))
                .unwrap_or(gui::Page::Discover);
            match gui::run_with_page(detected, None, page) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("GUI error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        None | Some("gui") => match gui::run(detected, None) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("GUI error: {err}");
                ExitCode::FAILURE
            }
        },
        Some(other) => {
            eprintln!("Unknown argument: {other}");
            print_help();
            ExitCode::FAILURE
        }
    }
}
