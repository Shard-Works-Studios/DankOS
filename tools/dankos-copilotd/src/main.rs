mod actions;
mod audio;
mod backend;
mod config;
mod input;
mod tap_hold;

use actions::Decision;
use audio::Recorder;
use config::{Backend, Config};
use input::{Listener, MenuCancel};
use std::process::{Command, Stdio};
use std::time::Instant;
use tap_hold::{Input, Output, TapHold};

fn running_apps() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("comm")).ok())
        .map(|s| s.trim().to_string())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn notify(summary: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "DankBot", "-i", "dankos-logo", summary, body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn main() {
    if let Err(e) = run() {
        eprintln!("dankos-copilotd: {e}");
        notify("DankBot", &e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cfg = Config::load(&Config::default_path())?;
    let mut listener = Listener::open().map_err(|e| e.to_string())?;
    let mut cancel =
        MenuCancel::new().map_err(|e| format!("uinput: {e} (need write access to /dev/uinput)"))?;
    eprintln!(
        "dankos-copilotd: listening on {} devices, hold = {} ms",
        listener.device_count(),
        cfg.hold_ms
    );

    let start = Instant::now();
    let now = || start.elapsed().as_millis() as u64;
    let mut sm = TapHold::new(cfg.hold_ms);
    let mut recorder: Option<Recorder> = None;
    let mut talk_started = 0u64;

    loop {
        let timeout = sm.timeout_in(now()).map(|ms| ms as i32).unwrap_or(-1);
        listener.wait(timeout).map_err(|e| e.to_string())?;
        let (supers, other) = listener.drain();

        let mut events: Vec<Input> = supers
            .iter()
            .map(|&down| {
                if down {
                    Input::SuperDown
                } else {
                    Input::SuperUp
                }
            })
            .collect();
        if other {
            events.push(Input::OtherDown);
        }
        if let Some(0) = sm.timeout_in(now()) {
            events.push(Input::Timeout);
        }

        for ev in events {
            match sm.handle(ev, now()) {
                Some(Output::KeepHolding) => {
                    notify("DankBot", "keep holding…");
                }
                Some(Output::StartTalk) => {
                    let _ = cancel.tap();
                    if paused_for_gaming(&cfg) {
                        eprintln!("dankos-copilotd: local AI paused while gaming/production app is active");
                        notify(
                            "DankBot",
                            "Paused while a game or production app is running.",
                        );
                        continue;
                    }
                    match Recorder::start() {
                        Ok(r) => {
                            recorder = Some(r);
                            talk_started = now();
                            notify("DankBot – Listening…", "Release Super to send.");
                        }
                        Err(e) => {
                            eprintln!("dankos-copilotd: cannot start pw-record: {e}");
                            notify("DankBot", &format!("Cannot start the microphone: {e}"));
                        }
                    }
                }
                Some(Output::StopTalk) => {
                    if let Some(r) = recorder.take() {
                        match r.stop() {
                            Ok(wav) => handle_clip(&cfg, wav),
                            Err(e) => {
                                eprintln!("dankos-copilotd: recording failed: {e}");
                                notify("DankBot", &format!("Recording failed: {e}"));
                            }
                        }
                    }
                }
                Some(Output::CancelTalk) => {
                    if let Some(r) = recorder.take() {
                        let _ = r.stop();
                    }
                }
                None => {}
            }
        }

        if recorder.is_some() && now() - talk_started > cfg.max_record_secs * 1000 {
            if let Some(r) = recorder.take() {
                if let Ok(wav) = r.stop() {
                    handle_clip(&cfg, wav);
                }
            }
        }
    }
}

fn paused_for_gaming(cfg: &Config) -> bool {
    if cfg.backend != Backend::Local || !cfg.local.pause_when_busy {
        return false;
    }
    let apps = running_apps();
    cfg.gaming
        .busy_processes
        .iter()
        .any(|p| apps.iter().any(|a| a == p))
}

fn handle_clip(cfg: &Config, wav: Vec<u8>) {
    let (url, token_file) = cfg.endpoint();
    let token = std::fs::read_to_string(config::expand_home(token_file)).unwrap_or_default();
    let req = backend::TurnRequest {
        protocol: "dankbot/1",
        input: backend::AudioInput {
            kind: "audio",
            format: "wav",
            sample_rate: 16000,
            channels: 1,
            audio_base64: backend::base64(&wav),
        },
        context: backend::Context {
            running_apps: running_apps(),
        },
    };
    match backend::send_turn(url, token.trim(), &req) {
        Ok(resp) => {
            eprintln!(
                "dankos-copilotd: heard {:?}, reply {:?}",
                resp.transcript, resp.reply
            );
            let body = if resp.transcript.trim().is_empty() {
                resp.reply.clone()
            } else {
                format!("{}\n{}", resp.transcript, resp.reply)
            };
            notify("DankBot", &body);
            for action in &resp.actions {
                match actions::decide(action) {
                    Decision::Run => {
                        if let Err(e) = actions::run_safe(action) {
                            eprintln!("dankos-copilotd: {}: {e}", action.kind);
                            notify("DankBot", &format!("{}: {e}", action.kind));
                        }
                    }
                    Decision::NeedsConfirmation => {
                        eprintln!(
                            "dankos-copilotd: {:?} {:?} needs your yes first (not run)",
                            action.kind, action.target
                        );
                        notify(
                            "DankBot",
                            &format!("{} {} needs your yes first.", action.kind, action.target),
                        );
                    }
                    Decision::Refuse => {
                        eprintln!("dankos-copilotd: refused action {:?}", action.kind);
                        notify("DankBot", &format!("Refused action {}", action.kind));
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("dankos-copilotd: bot request failed: {e}");
            notify("DankBot", &format!("Could not reach DankBot: {e}"));
        }
    }
}
