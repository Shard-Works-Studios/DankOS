use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub listen: String,
    pub whisper_model: String,
    pub ollama_url: String,
    pub ollama_model: String,
    pub ollama_unit: String,
    pub idle_secs: u64,
    pub whisper_vocabulary: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:8765".into(),
            whisper_model: "base.en".into(),
            ollama_url: "http://127.0.0.1:11434".into(),
            ollama_model: "qwen3.5:4b".into(),
            ollama_unit: "dankos-ollama.service".into(),
            idle_secs: 60,
            whisper_vocabulary: default_whisper_vocabulary(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let mut cfg = Self::default();
        let path = config_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            match toml::from_str::<Config>(&text) {
                Ok(parsed) => cfg = parsed,
                Err(err) => eprintln!(
                    "dankos-voice: {} could not be parsed: {err}",
                    path.display()
                ),
            }
        }
        if let Ok(v) = std::env::var("DANKOS_VOICE_LISTEN") {
            cfg.listen = v;
        }
        if let Ok(v) = std::env::var("DANKOS_VOICE_WHISPER_MODEL") {
            cfg.whisper_model = v;
        }
        if let Ok(v) = std::env::var("DANKOS_VOICE_OLLAMA_MODEL") {
            cfg.ollama_model = v;
        }
        if let Ok(v) = std::env::var("DANKOS_VOICE_OLLAMA_URL") {
            cfg.ollama_url = v;
        }
        if let Ok(v) = std::env::var("DANKOS_VOICE_IDLE_SECS") {
            if let Ok(secs) = v.parse() {
                cfg.idle_secs = secs;
            }
        }
        cfg
    }

    pub fn whisper_prompt(&self) -> String {
        self.whisper_vocabulary
            .iter()
            .map(|word| word.trim())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn whisper_path(&self) -> PathBuf {
        if self.whisper_model.ends_with(".bin") {
            PathBuf::from(&self.whisper_model)
        } else {
            data_dir().join(format!("ggml-{}.bin", self.whisper_model))
        }
    }

    pub fn whisper_url(&self) -> String {
        format!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{}.bin",
            self.whisper_model.trim_end_matches(".bin")
        )
    }
}

pub fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

pub fn data_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        PathBuf::from(xdg).join("dankos/voice")
    } else {
        home_dir().join(".local/share/dankos/voice")
    }
}

fn config_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        PathBuf::from(xdg).join("dankos/voice.toml")
    } else {
        home_dir().join(".config/dankos/voice.toml")
    }
}

pub fn ensure_parent(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

pub fn default_whisper_vocabulary() -> Vec<String> {
    [
        "DankOS",
        "Dank Builder",
        "DankBot",
        "Shardscape",
        "Brave",
        "Off-Brand Studio",
        "DankPrinter",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_vocabulary_covers_dankos_names() {
        let prompt = Config::default().whisper_prompt();
        for name in default_whisper_vocabulary() {
            assert!(prompt.contains(&name), "missing {name} in {prompt}");
        }
    }

    #[test]
    fn vocabulary_is_configurable() {
        let cfg: Config = toml::from_str(
            r#"
whisper_vocabulary = ["DankOS", "Custom Name"]
"#,
        )
        .unwrap();
        assert_eq!(cfg.whisper_prompt(), "DankOS, Custom Name");
    }
}
