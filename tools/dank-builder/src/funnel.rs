use std::process::{Command, Stdio};

pub fn funnel_target() -> String {
    format!("http://127.0.0.1:{}", crate::MCP_PORT)
}

pub fn start_funnel() -> Result<String, String> {
    let status = Command::new("tailscale")
        .args(["status", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Tailscale is not available: {e}"))?;
    if !status.status.success() {
        return Err("Tailscale is installed but not signed in.".into());
    }
    let output = Command::new("tailscale")
        .args(["funnel", "--bg", "--https=443", &funnel_target()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Could not start Tailscale Funnel: {e}"))?;
    let mut https_port = "443";
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let fallback = Command::new("tailscale")
            .args(["funnel", "--bg", "--https=8443", &funnel_target()])
            .output()
            .map_err(|e| format!("Could not start Tailscale Funnel: {e}"))?;
        if !fallback.status.success() {
            return Err(format!("Tailscale Funnel did not start: {}", err.trim()));
        }
        https_port = "8443";
    }
    let _ = crate::paths::ensure_private_dir(&crate::paths::builder_state());
    let _ = std::fs::write(funnel_port_path(), https_port);
    public_url().ok_or_else(|| "Tailscale Funnel started, but no public URL was reported.".into())
}

pub fn public_url() -> Option<String> {
    let output = Command::new("tailscale")
        .args(["funnel", "status"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    parse_funnel_url(&text)
}

pub fn parse_funnel_url(text: &str) -> Option<String> {
    for raw in text.split_whitespace() {
        let trimmed = raw.trim_matches(|ch: char| matches!(ch, '|' | '"' | '\'' | ','));
        if let Some(rest) = trimmed.strip_prefix("https://") {
            let host = rest.split('/').next().unwrap_or(rest);
            if host.ends_with(".ts.net") {
                return Some(format!("https://{host}"));
            }
        }
    }
    None
}

pub fn stop_funnel() {
    let port = std::fs::read_to_string(funnel_port_path()).unwrap_or_else(|_| "443".into());
    let port = port.trim();
    if port == "443" || port == "8443" || port == "10000" {
        let _ = Command::new("tailscale")
            .args(["funnel", &format!("--https={port}"), "off"])
            .status();
    }
    let _ = std::fs::remove_file(funnel_port_path());
}

fn funnel_port_path() -> std::path::PathBuf {
    crate::paths::builder_state().join("funnel-port")
}

pub fn funnel_alive() -> bool {
    public_url().is_some()
}
