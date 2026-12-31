use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErrorEntry {
    pub id: String,
    pub code: String,
    pub source: String,
    pub time: String,
    pub raw: String,
    pub explanation: String,
    pub count: u32,
    pub resolved: bool,
}

pub fn errors_path() -> PathBuf {
    crate::paths::builder_state().join("errors.jsonl")
}

pub fn explain(source: &str, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if source == "Ollama" || lower.contains("ollama") {
        if lower.contains("connection refused") || lower.contains("not running") {
            return "The local model engine is not running. Dank Builder starts it only when a task needs it.".into();
        }
        if lower.contains("not found") || lower.contains("pull") {
            return "The selected model is not downloaded yet. Open Settings, then Models, to download it.".into();
        }
        return "The local model engine reported a problem while loading or answering.".into();
    }
    if source == "Freefall" {
        if lower.contains("permission") || lower.contains("denied") {
            return "Screen sharing or control was denied. Grant it when KDE asks, then try again."
                .into();
        }
        return "Screen vision or control failed. Check that Freefall is installed and try the task again.".into();
    }
    if source == "agent" {
        return "The agent could not finish this step. Use Fix it to send the error back to Dank Builder.".into();
    }
    if source.contains("voice") {
        return "Speech recognition or spoken reply failed. Check the microphone and that speech models are installed.".into();
    }
    "Something went wrong. Open Details for the original message.".into()
}

pub fn record(code: &str, source: &str, raw: &str) -> Result<ErrorEntry, String> {
    crate::paths::ensure_private_dir(&crate::paths::builder_state()).map_err(|e| e.to_string())?;
    let mut entries = load()?;
    let redacted = redact(raw);
    if let Some(existing) = entries
        .iter_mut()
        .find(|e| !e.resolved && e.code == code && e.source == source && e.raw == redacted)
    {
        existing.count += 1;
        existing.time = now();
        let cloned = existing.clone();
        save(&entries)?;
        return Ok(cloned);
    }
    let entry = ErrorEntry {
        id: format!(
            "{}-{}",
            chrono::Local::now().timestamp_millis(),
            entries.len() + 1
        ),
        code: code.into(),
        source: source.into(),
        time: now(),
        raw: redacted,
        explanation: explain(source, raw),
        count: 1,
        resolved: false,
    };
    entries.push(entry.clone());
    save(&entries)?;
    Ok(entry)
}

pub fn load() -> Result<Vec<ErrorEntry>, String> {
    let path = errors_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        out.push(serde_json::from_str(line).map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn unresolved_count() -> usize {
    load()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.resolved)
        .count()
}

pub fn mark_resolved(id: &str) -> Result<(), String> {
    let mut entries = load()?;
    let Some(entry) = entries.iter_mut().find(|e| e.id == id) else {
        return Err("error entry not found".into());
    };
    entry.resolved = true;
    save(&entries)
}

fn save(entries: &[ErrorEntry]) -> Result<(), String> {
    let path = errors_path();
    crate::paths::ensure_private_dir(&crate::paths::builder_state()).map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    for entry in entries {
        writeln!(
            file,
            "{}",
            serde_json::to_string(entry).map_err(|e| e.to_string())?
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn redact(raw: &str) -> String {
    let mut out = raw.to_string();
    for marker in ["Bearer ", "token=", "api_key", "API_KEY", "password"] {
        if let Some(idx) = out.to_ascii_lowercase().find(&marker.to_ascii_lowercase()) {
            let end = (idx + marker.len() + 24).min(out.len());
            out.replace_range(idx..end, "[redacted]");
        }
    }
    out
}

fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S %Z").to_string()
}
