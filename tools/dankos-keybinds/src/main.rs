use dankos_keybinds::cheatsheet::{build_sheet, render_text};
use dankos_keybinds::defaults::Defaults;
use dankos_keybinds::kconfig::Ini;
use dankos_keybinds::merge::emit_shortcut_file;
use dankos_keybinds::migrate::{migrate, tiling_enabled, Paths};
use dankos_keybinds::stamp::Stamp;
use dankos_keybinds::toggle::{set_tiling, toggle};
use std::env;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("overlay");
    let result = match cmd {
        "migrate" => cmd_migrate(),
        "toggle" => cmd_toggle(),
        "on" => cmd_set(true),
        "off" => cmd_set(false),
        "status" => cmd_status(),
        "cheatsheet" => cmd_cheatsheet(args.iter().any(|a| a == "--json")),
        "emit" => cmd_emit(args.iter().any(|a| a == "--tiling")),
        "overlay" | "shortcuts" => cmd_overlay(),
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        other => Err(format!("unknown command: {other}")),
    };
    if let Err(err) = result {
        eprintln!("error: {err}");
        print_usage();
        process::exit(1);
    }
}

fn print_usage() {
    eprintln!("Usage: dankos-keybinds <migrate|toggle|on|off|status|cheatsheet|emit|overlay>");
}

fn paths() -> Result<Paths, String> {
    Paths::system()
}

fn cmd_migrate() -> Result<(), String> {
    let report = migrate(&paths()?)?;
    println!(
        "migrated: applied={} preserved={} stolen={} conflicts={}",
        report.applied.len(),
        report.preserved.len(),
        report.stolen.len(),
        report.conflicts.len()
    );
    for c in report.conflicts {
        println!("conflict: {c}");
    }
    Ok(())
}

fn cmd_toggle() -> Result<(), String> {
    let on = toggle(&paths()?)?;
    println!("tiling {}", if on { "on" } else { "off" });
    Ok(())
}

fn cmd_set(enabled: bool) -> Result<(), String> {
    set_tiling(&paths()?, enabled)?;
    println!("tiling {}", if enabled { "on" } else { "off" });
    Ok(())
}

fn cmd_status() -> Result<(), String> {
    let paths = paths()?;
    let defaults = Defaults::load(&paths.defaults)?;
    let kwinrc = Ini::load(&paths.kwinrc).map_err(|e| e.to_string())?;
    let stamp = Stamp::load(&paths.stamp);
    let tiling = tiling_enabled(&kwinrc, &stamp, &defaults);
    println!("version={}", stamp.version);
    println!("tiling={}", if tiling { "on" } else { "off" });
    for c in stamp.conflicts {
        println!("conflict={c}");
    }
    Ok(())
}

fn cmd_cheatsheet(json: bool) -> Result<(), String> {
    let paths = paths()?;
    let defaults = Defaults::load(&paths.defaults)?;
    let shortcuts = Ini::load(&paths.shortcuts).map_err(|e| e.to_string())?;
    let kwinrc = Ini::load(&paths.kwinrc).map_err(|e| e.to_string())?;
    let stamp = Stamp::load(&paths.stamp);
    let sheet = build_sheet(&defaults, &shortcuts, &kwinrc, &stamp);
    if json {
        println!("{}", serde_json_sheet(&sheet));
    } else {
        print!("{}", render_text(&sheet));
    }
    Ok(())
}

fn serde_json_sheet(sheet: &dankos_keybinds::cheatsheet::Sheet) -> String {
    let mut rows = String::from("[");
    for (i, row) in sheet.rows.iter().enumerate() {
        if i > 0 {
            rows.push(',');
        }
        rows.push_str(&format!(
            "{{\"keys\":{},\"label\":{},\"custom\":{}}}",
            json_str(&row.keys),
            json_str(&row.label),
            row.custom
        ));
    }
    rows.push(']');
    format!(
        "{{\"tiling\":{},\"version\":{},\"rows\":{rows}}}",
        sheet.tiling, sheet.version
    )
}

fn json_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn cmd_emit(tiling: bool) -> Result<(), String> {
    let path = dankos_keybinds::defaults::discover_defaults_path()
        .ok_or_else(|| "defaults.toml not found".to_string())?;
    let defaults = Defaults::load(&path)?;
    print!("{}", emit_shortcut_file(&defaults, tiling).render());
    Ok(())
}

fn cmd_overlay() -> Result<(), String> {
    #[cfg(feature = "gui")]
    {
        dankos_keybinds::gui::run_overlay()
    }
    #[cfg(not(feature = "gui"))]
    {
        cmd_cheatsheet(false)
    }
}
