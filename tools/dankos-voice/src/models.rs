use crate::config::{ensure_parent, Config};
use crate::stt::model_ready;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub fn spawn_fetch(cfg: Config, ready: Arc<AtomicBool>) {
    thread::spawn(move || {
        if std::env::var("DANKOS_VOICE_SKIP_FETCH").ok().as_deref() == Some("1") {
            ready.store(model_ready(&cfg.whisper_path()), Ordering::SeqCst);
            return;
        }
        if let Err(e) = ensure_whisper(&cfg) {
            eprintln!("dankos-voice: whisper model: {e}");
        }
        if let Err(e) = ensure_ollama(&cfg) {
            eprintln!("dankos-voice: ollama: {e}");
        }
        ready.store(
            model_ready(&cfg.whisper_path()) && ollama_has_model(&cfg),
            Ordering::SeqCst,
        );
    });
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

pub fn ensure_ollama(cfg: &Config) -> Result<(), String> {
    start_ollama(cfg)?;
    if ollama_has_model(cfg) {
        return Ok(());
    }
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

fn start_ollama(cfg: &Config) -> Result<(), String> {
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
    if Command::new("ollama")
        .arg("serve")
        .env("OLLAMA_HOST", "127.0.0.1:11434")
        .spawn()
        .is_ok()
    {
        for _ in 0..50 {
            if ollama_up(cfg) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
    }
    Err("Ollama is not running".into())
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

pub fn ollama_has_model(cfg: &Config) -> bool {
    let url = format!("{}/api/tags", cfg.ollama_url.trim_end_matches('/'));
    let Ok(resp) = ureq::get(&url).timeout(Duration::from_secs(3)).call() else {
        return false;
    };
    let Ok(value) = resp.into_json::<serde_json::Value>() else {
        return false;
    };
    value
        .get("models")
        .and_then(|m| m.as_array())
        .map(|models| {
            models.iter().any(|m| {
                m.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| {
                        n == cfg.ollama_model || n.starts_with(&format!("{}:", cfg.ollama_model))
                    })
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}
