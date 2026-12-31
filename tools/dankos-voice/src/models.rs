use crate::config::{data_dir, ensure_parent, Config};
use crate::stt::model_ready;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

pub fn fetch_models(cfg: &Config) -> Result<(), String> {
    if models_ready(cfg) {
        write_marker()?;
        return Ok(());
    }
    if std::env::var("DANKOS_VOICE_SKIP_FETCH").ok().as_deref() == Some("1") {
        return Ok(());
    }
    let result = (|| {
        ensure_whisper(cfg)?;
        ensure_ollama_model(cfg)?;
        write_marker()?;
        Ok(())
    })();
    stop_ollama(cfg);
    result
}

pub fn models_ready(cfg: &Config) -> bool {
    model_ready(&cfg.whisper_path()) && ollama_model_on_disk(cfg)
}

pub fn ensure_whisper(cfg: &Config) -> Result<(), String> {
    let path = cfg.whisper_path();
    if model_ready(&path) {
        return Ok(());
    }
    ensure_parent(&path).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("bin.part");
    let status = Command::new("curl")
        .args([
            "-fL",
            "--retry",
            "3",
            "--retry-delay",
            "2",
            "-o",
            tmp.to_str().ok_or("temp path")?,
            &cfg.whisper_url(),
        ])
        .status()
        .map_err(|e| format!("curl: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err("failed to download Whisper model".into());
    }
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn ensure_ollama_model(cfg: &Config) -> Result<(), String> {
    if ollama_model_on_disk(cfg) {
        return Ok(());
    }
    start_ollama(cfg)?;
    let status = Command::new("ollama")
        .args(["pull", &cfg.ollama_model])
        .env("OLLAMA_HOST", cfg.ollama_url.trim_start_matches("http://"))
        .status()
        .map_err(|e| format!("ollama pull: {e}"))?;
    if !status.success() {
        return Err(format!("ollama pull {} failed", cfg.ollama_model));
    }
    Ok(())
}

pub fn start_ollama(cfg: &Config) -> Result<(), String> {
    if ollama_up(cfg) {
        return Ok(());
    }
    let _ = Command::new("systemctl")
        .args(["--user", "start", &cfg.ollama_unit])
        .status();
    for _ in 0..50 {
        if ollama_up(cfg) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
    Err("Ollama is not running".into())
}

pub fn stop_ollama(cfg: &Config) {
    let _ = Command::new("systemctl")
        .args(["--user", "stop", &cfg.ollama_unit])
        .status();
}

pub fn ollama_up(cfg: &Config) -> bool {
    ureq::get(&format!(
        "{}/api/version",
        cfg.ollama_url.trim_end_matches('/')
    ))
    .timeout(Duration::from_secs(2))
    .call()
    .is_ok()
}

fn ollama_model_on_disk(cfg: &Config) -> bool {
    ollama_manifest_path(cfg).is_file()
}

fn ollama_manifest_path(cfg: &Config) -> PathBuf {
    let models = std::env::var("OLLAMA_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| crate::config::home_dir().join(".ollama/models"));
    let name = cfg
        .ollama_model
        .split(':')
        .next()
        .unwrap_or(&cfg.ollama_model);
    let tag = cfg
        .ollama_model
        .split_once(':')
        .map(|(_, tag)| tag)
        .unwrap_or("latest");
    models
        .join("manifests/registry.ollama.ai/library")
        .join(name)
        .join(tag)
}

fn marker_path() -> PathBuf {
    data_dir().join("models.ready")
}

fn write_marker() -> Result<(), String> {
    let path = marker_path();
    ensure_parent(&path).map_err(|e| e.to_string())?;
    std::fs::write(path, b"ready\n").map_err(|e| e.to_string())
}
