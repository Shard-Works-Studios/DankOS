use crate::wav::wav_to_mono_f32;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub trait SpeechToText: Send + Sync {
    fn transcribe_wav(&self, wav: &[u8]) -> Result<String, String>;
}

pub struct WhisperStt {
    cfg: crate::config::Config,
    model_path: PathBuf,
    ctx: Mutex<Option<WhisperContext>>,
}

impl WhisperStt {
    pub fn new(cfg: crate::config::Config) -> Self {
        let model_path = cfg.whisper_path();
        Self {
            cfg,
            model_path,
            ctx: Mutex::new(None),
        }
    }

    fn context(&self) -> Result<std::sync::MutexGuard<'_, Option<WhisperContext>>, String> {
        let mut guard = self
            .ctx
            .lock()
            .map_err(|_| "whisper lock poisoned".to_string())?;
        if guard.is_none() {
            if !self.model_path.is_file() {
                return Err(format!(
                    "Whisper model is not ready yet ({})",
                    self.model_path.display()
                ));
            }
            let path = self
                .model_path
                .to_str()
                .ok_or_else(|| "whisper model path is not utf-8".to_string())?;
            let ctx = WhisperContext::new_with_params(path, WhisperContextParameters::default())
                .map_err(|e| format!("failed to load Whisper model: {e}"))?;
            *guard = Some(ctx);
        }
        Ok(guard)
    }
}

impl SpeechToText for WhisperStt {
    fn transcribe_wav(&self, wav: &[u8]) -> Result<String, String> {
        crate::models::ensure_whisper(&self.cfg)?;
        if !model_ready(&self.model_path) {
            return Err(format!(
                "Whisper model is not ready yet ({})",
                self.model_path.display()
            ));
        }
        let samples = wav_to_mono_f32(wav)?;
        if samples.is_empty() {
            return Ok(String::new());
        }
        let guard = self.context()?;
        let ctx = guard.as_ref().unwrap();
        let mut state = ctx
            .create_state()
            .map_err(|e| format!("whisper state: {e}"))?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("en"));
        let prompt = self.cfg.whisper_prompt();
        if !prompt.is_empty() {
            params.set_initial_prompt(&prompt);
        }
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        state
            .full(params, &samples)
            .map_err(|e| format!("whisper transcribe: {e}"))?;
        let n = state.full_n_segments();
        let mut text = String::new();
        for i in 0..n {
            let segment = state
                .get_segment(i)
                .ok_or_else(|| format!("whisper segment {i} missing"))?;
            let piece = segment
                .to_str()
                .map_err(|e| format!("whisper segment: {e}"))?;
            text.push_str(piece.trim());
            text.push(' ');
        }
        Ok(text.trim().to_string())
    }
}

pub fn model_ready(path: &Path) -> bool {
    path.is_file()
        && path
            .metadata()
            .map(|m| m.len() > 1_000_000)
            .unwrap_or(false)
}
