use crate::coords::convert_point;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub fn install_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("DANKBUILDER_FREEFALL") {
        return PathBuf::from(dir);
    }
    PathBuf::from("/opt/dankos/freefall")
}

pub fn python(dir: &Path) -> PathBuf {
    dir.join("python/bin/python3")
}

pub fn brain_args(port: u16) -> Vec<String> {
    vec![
        "-I".into(),
        "-c".into(),
        "import sys; from freefall.cli import main; sys.argv[0] = 'freefall-brain'; sys.exit(main())".into(),
        "serve".into(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        port.to_string(),
    ]
}

pub fn start_brain(port: u16) -> Result<Child, String> {
    if port == crate::VOICE_PORT {
        return Err("Freefall must not bind the voice port 8765".into());
    }
    let dir = install_dir();
    let py = python(&dir);
    if !py.exists() {
        return Err(format!("Freefall Python is missing at {}", py.display()));
    }
    Command::new(py)
        .args(brain_args(port))
        .current_dir(&dir)
        .env("PYTHONNOUSERSITE", "1")
        .env("FREEFALL_PORT", port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())
}

pub fn start_client(port: u16) -> Result<Child, String> {
    let dir = install_dir();
    let client = dir.join("usr/bin/freefall-linux");
    if !client.exists() {
        return Err(format!(
            "Freefall client is missing at {}",
            client.display()
        ));
    }
    Command::new(client)
        .env("FREEFALL_PORT", port.to_string())
        .env(
            "FREEFALL_OWNER_BRAIN",
            format!("ws://127.0.0.1:{port}/v1/session"),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())
}

pub fn click_command(
    x: i32,
    y: i32,
    frame_w: u32,
    frame_h: u32,
    count: u8,
) -> Result<String, String> {
    let (px, py) = convert_point(x, y, frame_w, frame_h)?;
    if count >= 2 {
        Ok(format!("double {px} {py}"))
    } else {
        Ok(format!("click {px} {py}"))
    }
}

pub fn type_command(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("type \"{escaped}\"")
}

pub fn key_command(keys: &[String]) -> String {
    format!("press {}", keys.join("+"))
}

pub fn scroll_command(
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    frame_w: u32,
    frame_h: u32,
) -> Result<String, String> {
    let (px, py) = convert_point(x, y, frame_w, frame_h)?;
    Ok(format!("scroll {px} {py} {dx} {dy}"))
}

pub fn ports_are_separate(voice: u16, freefall: u16) -> bool {
    voice != freefall && freefall == crate::FREEFALL_PORT && voice == crate::VOICE_PORT
}
