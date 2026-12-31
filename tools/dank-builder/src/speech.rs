pub const KOKORO_SPEAKER_AF_HEART: i32 = 3;
pub const SAMPLE_RATE: u32 = 16_000;
pub const VAD_START_MS: u32 = 200;
pub const VAD_PREROLL_MS: u32 = 300;
pub const VAD_SILENCE_MS: u32 = 700;
pub const VAD_MAX_MS: u32 = 30_000;
pub const BARGE_IN_MS: u32 = 250;

pub fn kokoro_model_dir() -> std::path::PathBuf {
    crate::paths::data_home().join("dankos/dankbuilder/kokoro-multi-lang-v1_0")
}

pub fn silero_model() -> std::path::PathBuf {
    crate::paths::data_home().join("dankos/dankbuilder/silero_vad.onnx")
}

pub fn speak_with_kokoro(text: &str) -> Result<(), String> {
    let model = kokoro_model_dir().join("model.onnx");
    if !model.exists() {
        return Err(format!(
            "Kokoro model is not installed at {}",
            model.display()
        ));
    }
    let wav = crate::paths::runtime_dir().join("dank-builder/tts.wav");
    if let Some(parent) = wav.parent() {
        crate::paths::ensure_private_dir(parent).map_err(|e| e.to_string())?;
    }
    let status = std::process::Command::new("dank-builder-tts")
        .args(["--text", text, "--out", &wav.display().to_string()])
        .status();
    match status {
        Ok(s) if s.success() => {
            let play = std::process::Command::new("pw-play")
                .arg(&wav)
                .status()
                .map_err(|e| e.to_string())?;
            if play.success() {
                Ok(())
            } else {
                Err("pw-play failed".into())
            }
        }
        _ => fallback_espeak(text),
    }
}

fn fallback_espeak(text: &str) -> Result<(), String> {
    let status = std::process::Command::new("espeak-ng")
        .args(["-v", "en-us", text])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("spoken reply failed".into())
    }
}

pub fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        current.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
            current.clear();
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        out.push(trimmed.to_string());
    }
    out
}
