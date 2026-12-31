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
    if !command_exists("notify-send") {
        println!("{APP_NAME}: {body}");
        return false;
    }
    let mut child = match Command::new("notify-send")
        .args([
            "--app-name",
            APP_NAME,
            "--icon",
            ICON_NAME,
            "--expire-time",
            "20000",
            "--action=update=Update now",
            APP_NAME,
            body,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return false,
    };

    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(_) => return false,
        }
    }
    let output = child.wait_with_output().ok();
    output
        .map(|out| String::from_utf8_lossy(&out.stdout).trim() == "update")
        .unwrap_or(false)
}

pub fn launch_update_terminal(immutable: bool) {
    let bin = if immutable {
        "/usr/local/bin/dankos-immutable-update"
    } else {
        "/usr/local/bin/dankos-update"
    };
    let pause = format!("DANKOS_UPDATE_PAUSE=1 {bin} --apply");
    if command_exists("konsole") {
        let _ = Command::new("setsid")
            .args([
                "-f",
                "konsole",
                "-e",
                "env",
                "DANKOS_UPDATE_PAUSE=1",
                bin,
                "--apply",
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
                "--apply",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }
    let _ = pause;
}
