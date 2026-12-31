use dankos_update::check::{
    evaluate_check, format_check_line, format_notify_body, should_notify, CheckOutcome, Edition,
};
use dankos_update::collect::collect_pending;
use dankos_update::config::UpdateConfig;
use dankos_update::edition::{detect_edition, parse_edition_flag};
use dankos_update::immutable::{apply_immutable, print_immutable_status, rollback_immutable};
use dankos_update::net::is_online;
use dankos_update::notify::{
    launch_rollback_terminal, launch_update_terminal, notify_plain, notify_result,
    notify_update_action,
};
use dankos_update::regular::{apply_regular, print_regular_status, rollback_regular};
use dankos_update::state::UpdateState;
use dankos_update::tray::{request_reboot, run_tray};
use std::env;
use std::io::{self, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Update,
    Apply,
    Check,
    Notify,
    Status,
    Rollback,
    Tray,
    Reboot,
}

struct Cli {
    mode: Mode,
    dry_run: bool,
    edition: Option<Edition>,
    rollback_target: Option<String>,
}

fn main() {
    let argv0 = env::args().next().unwrap_or_else(|| "dankos-update".into());
    let cli = match parse_cli(env::args().skip(1).collect()) {
        Ok(cli) => cli,
        Err(msg) => {
            eprintln!("{msg}");
            print_usage();
            std::process::exit(2);
        }
    };
    let edition = detect_edition(&argv0, cli.edition);
    let code = run(edition, cli);
    pause_if_requested();
    std::process::exit(code);
}

fn parse_cli(args: Vec<String>) -> Result<Cli, String> {
    let mut cli = Cli {
        mode: Mode::Update,
        dry_run: false,
        edition: None,
        rollback_target: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => cli.mode = Mode::Check,
            "--notify" => cli.mode = Mode::Notify,
            "--apply" => cli.mode = Mode::Apply,
            "--status" => cli.mode = Mode::Status,
            "--tray" => cli.mode = Mode::Tray,
            "--reboot" => cli.mode = Mode::Reboot,
            "--dry-run" => cli.dry_run = true,
            "--rollback" => {
                cli.mode = Mode::Rollback;
                if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    cli.rollback_target = Some(args[i + 1].clone());
                    i += 1;
                }
            }
            "--edition" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err("error: --edition requires regular or immutable".into());
                };
                cli.edition = parse_edition_flag(value);
                if cli.edition.is_none() {
                    return Err(format!("error: unknown edition: {value}"));
                }
            }
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            other => return Err(format!("error: unknown option: {other}")),
        }
        i += 1;
    }
    Ok(cli)
}

fn print_usage() {
    println!(
        "Usage: dankos-update [OPTIONS]

System updater for DankOS Regular and Immutable editions.

Options:
  --check           Check pending updates and print a summary.
  --notify          Check pending updates and send a KDE notification
                    with an Update now action when updates exist.
  --apply           Apply pending updates. Always takes a snapshot first.
  --status          Show updater, snapshot, and timer state.
  --rollback [ID]   Restore the pre-update snapshot or previous deployment.
  --tray            Show the DankOS Updater tray item.
  --reboot          Reboot after a staged update or rollback.
  --edition NAME    Force regular or immutable behavior.
  --dry-run         Print planned actions without modifying the system.
  -h, --help        Show this help message and exit."
    );
}

fn run(edition: Edition, cli: Cli) -> i32 {
    let cfg = UpdateConfig::load();
    match cli.mode {
        Mode::Check => cmd_check(edition, &cfg),
        Mode::Notify => cmd_notify(edition, &cfg),
        Mode::Status => {
            match edition {
                Edition::Regular => print_regular_status(),
                Edition::Immutable => print_immutable_status(&cfg),
            }
            0
        }
        Mode::Rollback => cmd_rollback(edition, &cfg, cli.rollback_target.as_deref(), cli.dry_run),
        Mode::Tray => run_tray(edition == Edition::Immutable),
        Mode::Reboot => {
            request_reboot();
            0
        }
        Mode::Update | Mode::Apply => cmd_apply(edition, &cfg, cli.dry_run),
    }
}

fn cmd_check(edition: Edition, cfg: &UpdateConfig) -> i32 {
    let outcome = current_outcome(edition, cfg);
    println!("{}", format_check_line(edition, &outcome));
    0
}

fn cmd_notify(edition: Edition, cfg: &UpdateConfig) -> i32 {
    let outcome = current_outcome(edition, cfg);
    if !should_notify(&outcome) {
        return 0;
    }
    let CheckOutcome::Pending(pending) = outcome else {
        return 0;
    };
    let body = format_notify_body(edition, &pending);
    if notify_update_action(&body) {
        launch_update_terminal(edition == Edition::Immutable);
    } else if std::env::var_os("DANKOS_UPDATE_NOTIFY_LOG").is_some() {
        notify_plain("DankOS Updater", &body);
    }
    0
}

fn cmd_apply(edition: Edition, cfg: &UpdateConfig, dry_run: bool) -> i32 {
    if dry_run {
        return match edition {
            Edition::Regular => apply_regular(cfg, &Default::default(), true),
            Edition::Immutable => apply_immutable(cfg, &Default::default(), true),
        };
    }
    if !is_online() {
        eprintln!("No network; skipped update.");
        notify_plain("DankOS Updater", "No network; skipped update.");
        return 1;
    }
    let pending = collect_pending(edition, cfg);
    let code = match edition {
        Edition::Regular => apply_regular(cfg, &pending, false),
        Edition::Immutable => apply_immutable(cfg, &pending, false),
    };
    finish_with_feedback(edition, code, true);
    code
}

fn cmd_rollback(edition: Edition, cfg: &UpdateConfig, target: Option<&str>, dry_run: bool) -> i32 {
    let code = match edition {
        Edition::Regular => rollback_regular(dry_run),
        Edition::Immutable => rollback_immutable(cfg, target, dry_run),
    };
    if !dry_run {
        finish_with_feedback(edition, code, false);
    }
    code
}

fn finish_with_feedback(edition: Edition, code: i32, after_update: bool) {
    if env::var_os("DANKOS_UPDATE_PREFIX").is_some() {
        return;
    }
    let state = UpdateState::load();
    let success = code == 0;
    let body = if success {
        if state.reboot_required {
            if after_update {
                "The full system update finished. Reboot to complete it.".to_string()
            } else {
                "Rollback is staged. Reboot to finish.".to_string()
            }
        } else if after_update {
            "The full system update finished.".to_string()
        } else {
            "Rollback finished.".to_string()
        }
    } else if after_update {
        "The update did not finish. You can roll back the last snapshot.".to_string()
    } else {
        "Rollback failed.".to_string()
    };
    let action = notify_result(
        success,
        &body,
        success && state.reboot_required,
        after_update && (!success || state.reboot_required),
    );
    match action.as_deref() {
        Some("reboot") => request_reboot(),
        Some("rollback") => launch_rollback_terminal(edition == Edition::Immutable),
        _ => {}
    }
}

fn current_outcome(edition: Edition, cfg: &UpdateConfig) -> CheckOutcome {
    let online = is_online();
    if !online {
        return CheckOutcome::Offline;
    }
    evaluate_check(true, collect_pending(edition, cfg))
}

fn pause_if_requested() {
    if env::var("DANKOS_UPDATE_PAUSE").ok().as_deref() == Some("1") {
        println!();
        print!("Press Enter to close...");
        let _ = io::stdout().flush();
        let mut buf = String::new();
        let _ = io::stdin().read_line(&mut buf);
    }
}
