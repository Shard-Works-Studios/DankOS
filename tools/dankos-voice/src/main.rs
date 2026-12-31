mod config;
mod llm;
mod models;
mod protocol;
mod server;
mod stt;
mod wav;

use config::Config;
use llm::OllamaChat;
use server::App;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use stt::WhisperStt;

fn main() {
    if let Err(e) = run() {
        eprintln!("dankos-voice: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cfg = Config::load();
    let ready = Arc::new(AtomicBool::new(false));
    models::spawn_fetch(cfg.clone(), ready.clone());
    let app = App {
        stt: Arc::new(WhisperStt::new(cfg.whisper_path())),
        llm: Arc::new(OllamaChat {
            url: cfg.ollama_url.clone(),
            model: cfg.ollama_model.clone(),
        }),
        ready,
    };
    server::serve(&cfg.listen, app)
}
