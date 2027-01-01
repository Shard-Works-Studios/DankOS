use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub fn prefix() -> Option<PathBuf> {
    env::var_os("DANKOS_UPDATE_PREFIX").map(PathBuf::from)
}

pub fn rooted(path: &str) -> PathBuf {
    match prefix() {
        Some(prefix) => prefix.join(path.trim_start_matches('/')),
        None => PathBuf::from(path),
    }
}

pub fn read_to_string(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn enable_grokbot(dry_run: bool) {
    if dry_run {
        println!("[dry-run] Enable Grok Bot with dankos-grokbot-enable");
        return;
    }
    let helper = rooted("/usr/local/bin/dankos-grokbot-enable");
    if helper.is_file() {
        let helper_s = helper.to_string_lossy().into_owned();
        let code = run_priv(&helper_s, &[]).unwrap_or(1);
        if code != 0 {
            eprintln!("warning: dankos-grokbot-enable exited with status {code}");
        }
    }
}

pub fn command_exists(name: &str) -> bool {
    if name.contains('/') {
        return Path::new(name).is_file();
    }
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

pub fn run(program: &str, args: &[&str]) -> io::Result<Output> {
    let mut cmd = Command::new(program);
    if program == "snapper" {
        cmd.env("LC_ALL", "C");
    }
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
}

pub fn run_inherit(program: &str, args: &[&str]) -> io::Result<i32> {
    let mut cmd = Command::new(program);
    if program == "snapper" {
        cmd.env("LC_ALL", "C");
    }
    let status = cmd
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()?;
    Ok(status.code().unwrap_or(1))
}

pub fn run_capture(program: &str, args: &[&str]) -> (i32, String, String) {
    match run(program, args) {
        Ok(output) => (
            output.status.code().unwrap_or(1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(_) => (127, String::new(), format!("{program}: not found")),
    }
}

pub fn run_priv(program: &str, args: &[&str]) -> io::Result<i32> {
    if is_root() || prefix().is_some() || privileged() {
        return run_inherit(program, args);
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "root privileges required",
    ))
}

pub fn run_priv_capture(program: &str, args: &[&str]) -> (i32, String, String) {
    if is_root() || prefix().is_some() || privileged() {
        return run_capture(program, args);
    }
    (1, String::new(), "root privileges required".to_string())
}

pub fn privileged() -> bool {
    env::var("DANKOS_UPDATE_PRIVILEGED").ok().as_deref() == Some("1")
}

pub fn elevate(args: &[String]) -> i32 {
    if is_root() || prefix().is_some() {
        return 0;
    }
    let helper = rooted("/usr/lib/dankos/dankos-update");
    let helper_s = if helper.is_file() {
        helper.to_string_lossy().into_owned()
    } else {
        env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "dankos-update".to_string())
    };
    if !command_exists("pkexec") {
        eprintln!("error: pkexec is required for org.dankos.update");
        return 1;
    }
    let mut pk_args = vec![helper_s, "--privileged".to_string()];
    pk_args.extend(args.iter().cloned());
    let refs: Vec<&str> = pk_args.iter().map(String::as_str).collect();
    run_inherit("pkexec", &refs).unwrap_or(1)
}

pub fn is_root() -> bool {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(euid) = rest.split_whitespace().nth(1) {
                    return euid == "0";
                }
            }
        }
    }
    false
}

pub fn eprint_cmd_failure(program: &str, code: i32, stderr: &str) {
    let _ = writeln!(
        io::stderr(),
        "error: {program} failed with status {code}{}",
        if stderr.trim().is_empty() {
            String::new()
        } else {
            format!(": {}", stderr.trim())
        }
    );
}

pub fn ensure_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

pub fn write_string(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)
}
