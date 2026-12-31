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
    if std::env::args().any(|arg| arg == "--fetch-models") {
        return models::fetch_models(&cfg);
    }
    let ready = Arc::new(AtomicBool::new(models::models_ready(&cfg)));
    let app = App {
        stt: Arc::new(WhisperStt::new(cfg.clone())),
        llm: Arc::new(OllamaChat { cfg: cfg.clone() }),
        ready,
    };
    let result = server::serve_with_idle(&cfg.listen, app, cfg.idle_secs);
    models::stop_ollama(&cfg);
    result
}
