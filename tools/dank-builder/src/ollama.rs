use serde_json::json;
use std::time::Duration;

pub const HOST: &str = "http://127.0.0.1:11434";

pub fn env_pairs() -> Vec<(&'static str, &'static str)> {
    vec![
        ("OLLAMA_HOST", "127.0.0.1:11434"),
        ("OLLAMA_MAX_LOADED_MODELS", "1"),
        ("OLLAMA_NUM_PARALLEL", "1"),
        ("OLLAMA_KEEP_ALIVE", "30s"),
        ("OLLAMA_FLASH_ATTENTION", "1"),
        ("OLLAMA_KV_CACHE_TYPE", "q8_0"),
    ]
}

pub fn running() -> bool {
    ureq::get(&format!("{HOST}/api/version"))
        .timeout(Duration::from_secs(2))
        .call()
        .is_ok()
}

pub fn loaded_models() -> Result<Vec<String>, String> {
    let response = ureq::get(&format!("{HOST}/api/ps"))
        .timeout(Duration::from_secs(3))
        .call()
        .map_err(|e| e.to_string())?;
    let value: serde_json::Value = response.into_json().map_err(|e| e.to_string())?;
    Ok(value
        .get("models")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(str::to_string))
        .collect())
}

pub fn unload_all() -> Result<(), String> {
    if !running() {
        return Ok(());
    }
    for model in loaded_models()? {
        let _ = ureq::post(&format!("{HOST}/api/generate"))
            .timeout(Duration::from_secs(10))
            .send_json(json!({"model": model, "keep_alive": 0}));
    }
    Ok(())
}

pub fn start_managed() -> Result<(), String> {
    if running() {
        if unmanaged_conflict()? {
            return Err(
                "Another Ollama instance is already running. Dank Builder will not stop it.".into(),
            );
        }
        return Ok(());
    }
    let status = std::process::Command::new("systemctl")
        .args(["--user", "start", "dankos-ollama.service"])
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("could not start dankos-ollama.service".into());
    }
    for _ in 0..50 {
        if running() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("Ollama did not start".into())
}

pub fn stop_managed() -> Result<(), String> {
    unload_all()?;
    let _ = std::process::Command::new("systemctl")
        .args(["--user", "stop", "dankos-ollama.service"])
        .status();
    Ok(())
}

fn unmanaged_conflict() -> Result<bool, String> {
    let output = std::process::Command::new("systemctl")
        .args(["--user", "is-active", "dankos-ollama.service"])
        .output()
        .map_err(|e| e.to_string())?;
    let active = String::from_utf8_lossy(&output.stdout).trim() == "active";
    Ok(running() && !active)
}

pub fn pull(model: &str) -> Result<(), String> {
    start_managed()?;
    let status = std::process::Command::new("ollama")
        .args(["pull", model])
        .env("OLLAMA_HOST", "127.0.0.1:11434")
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("ollama pull {model} failed"))
    }
}
