use crate::sys::{command_exists, run_capture};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const APP_NAME: &str = "DankOS Updater";
const ICON_NAME: &str = "dankos-logo";

pub fn notify_plain(summary: &str, body: &str) {
    if !command_exists("notify-send") {
        println!("{summary}: {body}");
        return;
    }
    let _ = Command::new("notify-send")
        .args(["--app-name", APP_NAME, "--icon", ICON_NAME, summary, body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub fn notify_progress(replace_id: Option<&str>, body: &str) -> Option<String> {
    if !command_exists("notify-send") {
        println!("{body}");
        return replace_id.map(ToOwned::to_owned);
    }
    let mut args = vec![
        "--app-name".to_string(),
        APP_NAME.to_string(),
        "--icon".to_string(),
        ICON_NAME.to_string(),
        "--print-id".to_string(),
        APP_NAME.to_string(),
        body.to_string(),
    ];
    if let Some(id) = replace_id {
        args.insert(0, id.to_string());
        args.insert(0, "--replace-id".to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, stdout, _) = run_capture("notify-send", &arg_refs);
    if code == 0 {
        let id = stdout.trim();
        if !id.is_empty() {
            return Some(id.to_string());
        }
    }
    replace_id.map(ToOwned::to_owned)
}

pub fn notify_update_action(body: &str) -> bool {
    notify_choice(body, &[("update", "Update now")]).as_deref() == Some("update")
}

pub fn notify_result(success: bool, body: &str, reboot: bool, rollback: bool) -> Option<String> {
    let summary = if success {
        "DankOS update complete"
    } else {
        "DankOS update failed"
    };
    println!("{summary}: {body}");
    let mut actions = Vec::new();
    if reboot {
        actions.push(("reboot", "Reboot now"));
    }
    if rollback {
        actions.push(("rollback", "Roll back last update"));
    }
    notify_choice(&format!("{summary}. {body}"), &actions)
}

fn notify_choice(body: &str, actions: &[(&str, &str)]) -> Option<String> {
    if !command_exists("notify-send") {
        println!("{APP_NAME}: {body}");
        return None;
    }
    let mut args = vec![
        "--app-name".to_string(),
        APP_NAME.to_string(),
        "--icon".to_string(),
        ICON_NAME.to_string(),
        "--expire-time".to_string(),
        "20000".to_string(),
    ];
    for (key, label) in actions {
        args.push(format!("--action={key}={label}"));
    }
    args.push(APP_NAME.to_string());
    args.push(body.to_string());
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut child = match Command::new("notify-send")
        .args(arg_refs)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return None,
    };

    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
    let output = child.wait_with_output().ok()?;
    let action = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if action.is_empty() {
        None
    } else {
        Some(action)
    }
}

pub fn launch_update_terminal(immutable: bool) {
    launch_terminal(immutable, "--apply");
}

pub fn launch_rollback_terminal(immutable: bool) {
    launch_terminal(immutable, "--rollback");
}

fn launch_terminal(immutable: bool, mode: &str) {
    let bin = updater_bin(immutable);
    if command_exists("konsole") {
        let _ = Command::new("setsid")
            .args([
                "-f",
                "konsole",
                "-e",
                "env",
                "DANKOS_UPDATE_PAUSE=1",
                bin,
                mode,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }
    if command_exists("xdg-terminal-exec") {
        let _ = Command::new("setsid")
            .args([
                "-f",
                "xdg-terminal-exec",
                "env",
                "DANKOS_UPDATE_PAUSE=1",
                bin,
                mode,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn updater_bin(immutable: bool) -> &'static str {
    if immutable {
        "/usr/local/bin/dankos-immutable-update"
    } else {
        "/usr/local/bin/dankos-update"
    }
}
