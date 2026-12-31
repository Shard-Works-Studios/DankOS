use dankos_update::check::{
    evaluate_check, format_check_line, format_notify_body, should_notify, CheckOutcome, Edition,
};
use dankos_update::collect::collect_pending;
use dankos_update::config::UpdateConfig;
use dankos_update::edition::{detect_edition, parse_edition_flag};
use dankos_update::immutable::{apply_immutable, print_immutable_status, rollback_immutable};
use dankos_update::net::is_online;
use dankos_update::notify::{launch_update_terminal, notify_plain, notify_update_action};
use dankos_update::regular::{apply_regular, print_regular_status, rollback_regular};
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
  --rollback [ID]   Stage a rollback to the previous snapshot or deployment.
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
        Mode::Rollback => match edition {
            Edition::Regular => rollback_regular(cli.dry_run),
            Edition::Immutable => {
                rollback_immutable(&cfg, cli.rollback_target.as_deref(), cli.dry_run)
            }
        },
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
    match edition {
        Edition::Regular => apply_regular(cfg, &pending, false),
        Edition::Immutable => apply_immutable(cfg, &pending, false),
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
