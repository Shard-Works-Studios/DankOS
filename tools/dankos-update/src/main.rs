use dankos_update::boot::{check_and_fallback, mark_complete};
use dankos_update::check::{
    evaluate_check, format_check_line, format_notify_body, should_notify, CheckOutcome, Edition,
};
use dankos_update::collect::collect_pending;
use dankos_update::config::UpdateConfig;
use dankos_update::edition::{detect_edition, parse_edition_flag};
use dankos_update::gui::{parse_screen, run_gui, Screen};
use dankos_update::immutable::{
    apply_immutable, print_immutable_status, rollback_immutable, write_active_and_sync,
};
use dankos_update::limine::pin_root_subvol;
use dankos_update::migrate::{migrate, rollback_migration};
use dankos_update::net::is_online;
use dankos_update::notify::{launch_update_window, notify_plain, notify_update_action};
use dankos_update::regular::{apply_regular, print_regular_status, rollback_regular};
use dankos_update::sys::{elevate, is_root, prefix};
use std::env;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Gui,
    Apply,
    Check,
    Notify,
    Status,
    Rollback,
    Migrate,
    RollbackMigration,
    BootGuard,
    BootComplete,
}

struct Cli {
    mode: Mode,
    dry_run: bool,
    privileged: bool,
    edition: Option<Edition>,
    rollback_target: Option<String>,
    screen: Option<Screen>,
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
    if cli.privileged {
        env::set_var("DANKOS_UPDATE_PRIVILEGED", "1");
    }
    let edition = detect_edition(&argv0, cli.edition);
    let mut cli = cli;
    if cli.dry_run && cli.mode == Mode::Gui {
        cli.mode = Mode::Apply;
    }
    std::process::exit(run(edition, cli));
}

fn parse_cli(args: Vec<String>) -> Result<Cli, String> {
    let mut cli = Cli {
        mode: Mode::Gui,
        dry_run: false,
        privileged: false,
        edition: None,
        rollback_target: None,
        screen: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--gui" => cli.mode = Mode::Gui,
            "--screen" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err(
                        "error: --screen requires idle, updating, done, error, or rollback".into(),
                    );
                };
                cli.screen = parse_screen(value);
                if cli.screen.is_none() {
                    return Err(format!("error: unknown screen: {value}"));
                }
                cli.mode = Mode::Gui;
            }
            "--check" => cli.mode = Mode::Check,
            "--notify" => cli.mode = Mode::Notify,
            "--apply" => cli.mode = Mode::Apply,
            "--status" => cli.mode = Mode::Status,
            "--boot-guard" => cli.mode = Mode::BootGuard,
            "--boot-complete" => cli.mode = Mode::BootComplete,
            "--migrate" => cli.mode = Mode::Migrate,
            "--rollback-migration" => cli.mode = Mode::RollbackMigration,
            "--privileged" => cli.privileged = true,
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
  --gui             Open the native updater window.
  --screen NAME     Open the window on idle, updating, done, error, or rollback.
  --check           Check pending updates and print a summary.
  --notify          Check pending updates and send a KDE notification
                    with an Update now action when updates exist.
  --apply           Apply pending updates. Always takes a snapshot first.
  --status          Show updater, snapshot, and timer state.
  --rollback [ID]   Restore the pre-update snapshot or previous deployment.
  --migrate         Move a 29.1 install onto the updater and rollback layout.
  --rollback-migration
                    Restore the pre-migration snapshot and boot layout.
  --boot-guard      Count a pending boot and fall back after a failed boot.
  --boot-complete   Mark the current boot healthy.
  --privileged      Run the already-authorized root helper.
  --edition NAME    Force regular or immutable behavior.
  --dry-run         Print planned actions without modifying the system.
  -h, --help        Show this help message and exit."
    );
}

fn run(edition: Edition, cli: Cli) -> i32 {
    let cfg = UpdateConfig::load();
    match cli.mode {
        Mode::Gui => run_gui(edition == Edition::Immutable, cli.screen),
        Mode::Check => {
            println!(
                "{}",
                format_check_line(edition, &current_outcome(edition, &cfg))
            );
            0
        }
        Mode::Notify => cmd_notify(edition, &cfg),
        Mode::Status => {
            match edition {
                Edition::Regular => print_regular_status(),
                Edition::Immutable => print_immutable_status(&cfg),
            }
            0
        }
        Mode::BootGuard => cmd_boot_guard(edition, &cfg),
        Mode::BootComplete => {
            let _ = mark_complete();
            0
        }
        Mode::Rollback => cmd_privileged(edition, &cli, || match edition {
            Edition::Regular => rollback_regular(cli.dry_run),
            Edition::Immutable => {
                rollback_immutable(&cfg, cli.rollback_target.as_deref(), cli.dry_run)
            }
        }),
        Mode::Apply => cmd_privileged(edition, &cli, || cmd_apply(edition, &cfg, cli.dry_run)),
        Mode::Migrate => cmd_privileged(edition, &cli, || migrate(edition, cli.dry_run)),
        Mode::RollbackMigration => {
            cmd_privileged(edition, &cli, || rollback_migration(edition, cli.dry_run))
        }
    }
}

fn cmd_privileged(edition: Edition, cli: &Cli, work: impl FnOnce() -> i32) -> i32 {
    if cli.dry_run || is_root() || prefix().is_some() || cli.privileged {
        return work();
    }
    let mut args = vec![
        "--edition".to_string(),
        match edition {
            Edition::Regular => "regular".to_string(),
            Edition::Immutable => "immutable".to_string(),
        },
    ];
    match cli.mode {
        Mode::Apply => args.push("--apply".into()),
        Mode::Migrate => args.push("--migrate".into()),
        Mode::RollbackMigration => args.push("--rollback-migration".into()),
        Mode::Rollback => {
            args.push("--rollback".into());
            if let Some(target) = &cli.rollback_target {
                args.push(target.clone());
            }
        }
        _ => {}
    }
    elevate(&args)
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
        launch_update_window(edition == Edition::Immutable);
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
        dankos_update::progress::fail("DANKOS-UPD-OFFLINE", "No network connection");
        eprintln!("No network; skipped update.");
        notify_plain("DankOS Updater", "No network; skipped update.");
        return 1;
    }
    let pending = collect_pending(edition, cfg);
    match edition {
        Edition::Regular => apply_regular(cfg, &pending, false),
        Edition::Immutable => apply_immutable(cfg, &pending, false),
    }
}

fn cmd_boot_guard(edition: Edition, cfg: &UpdateConfig) -> i32 {
    match check_and_fallback() {
        Ok(Some(previous)) => {
            eprintln!("Boot failed; falling back to {previous}");
            match edition {
                Edition::Regular => {
                    let _ = pin_root_subvol(&previous);
                }
                Edition::Immutable => {
                    let _ = write_active_and_sync(cfg, &previous);
                }
            }
            if prefix().is_none() {
                let _ = dankos_update::sys::run_priv("systemctl", &["--no-block", "reboot"]);
            }
            0
        }
        Ok(None) => 0,
        Err(err) => {
            eprintln!("error: {err}");
            1
        }
    }
}

fn current_outcome(edition: Edition, cfg: &UpdateConfig) -> CheckOutcome {
    if !is_online() {
        return CheckOutcome::Offline;
    }
    evaluate_check(true, collect_pending(edition, cfg))
}
