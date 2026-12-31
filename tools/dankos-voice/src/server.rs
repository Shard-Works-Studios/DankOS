use crate::llm::ChatModel;
use crate::protocol::{
    decode_base64, health, parse_model_reply, TurnRequest, TurnResponse, PROTOCOL,
};
use crate::stt::SpeechToText;
use std::net::TcpListener;
use std::os::fd::FromRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub struct App {
    pub stt: Arc<dyn SpeechToText>,
    pub llm: Arc<dyn ChatModel>,
    pub ready: Arc<AtomicBool>,
}

pub fn serve_with_idle(listen: &str, app: App, idle_secs: u64) -> Result<(), String> {
    let server = if let Some(listener) = systemd_listener() {
        Server::from_listener(listener, None).map_err(|e| format!("systemd socket: {e}"))?
    } else {
        Server::http(listen).map_err(|e| format!("listen {listen}: {e}"))?
    };
    eprintln!("dankos-voice: listening on http://{listen}");
    loop {
        let request = if idle_secs == 0 {
            match server.recv() {
                Ok(request) => request,
                Err(e) => return Err(e.to_string()),
            }
        } else {
            match server.recv_timeout(Duration::from_secs(idle_secs)) {
                Ok(Some(request)) => request,
                Ok(None) => {
                    eprintln!("dankos-voice: idle for {idle_secs}s, exiting");
                    return Ok(());
                }
                Err(e) => return Err(e.to_string()),
            }
        };
        handle(request, &app);
    }
}

fn systemd_listener() -> Option<TcpListener> {
    let pid = std::env::var("LISTEN_PID").ok()?.parse::<u32>().ok()?;
    if pid != std::process::id() {
        return None;
    }
    let fds = std::env::var("LISTEN_FDS").ok()?.parse::<i32>().ok()?;
    if fds < 1 {
        return None;
    }
    std::env::remove_var("LISTEN_PID");
    std::env::remove_var("LISTEN_FDS");
    Some(unsafe { TcpListener::from_raw_fd(3) })
}

fn handle(mut request: Request, app: &App) {
    let url = request.url().to_string();
    let method = request.method().clone();
    let result = match (method, url.as_str()) {
        (Method::Get, "/v1/health") | (Method::Get, "/v1/health/") => {
            json_ok(&health(app.ready.load(Ordering::SeqCst)))
        }
        (Method::Post, "/v1/turn") | (Method::Post, "/v1/turn/") => {
            let mut body = Vec::new();
            if request.as_reader().read_to_end(&mut body).is_err() {
                json_err(400, "could not read body")
            } else {
                match handle_turn(&body, app) {
                    Ok(resp) => json_ok(&resp),
                    Err(e) => json_err(400, &e),
                }
            }
        }
        _ => json_err(404, "not found"),
    };
    let _ = request.respond(result);
}

pub fn handle_turn(body: &[u8], app: &App) -> Result<TurnResponse, String> {
    let req: TurnRequest = serde_json::from_slice(body).map_err(|e| format!("bad json: {e}"))?;
    if !req.protocol.is_empty() && req.protocol != PROTOCOL {
        return Err(format!("unsupported protocol {}", req.protocol));
    }
    let transcript = match req.input.kind.as_str() {
        "text" => req.input.text.trim().to_string(),
        "audio" | "" => {
            if req.input.audio_base64.is_empty() {
                return Err("audio_base64 is required".into());
            }
            if !req.input.format.is_empty() && req.input.format != "wav" {
                return Err("only wav audio is supported".into());
            }
            if req.input.sample_rate != 0 && req.input.sample_rate != 16_000 {
                return Err("sample_rate must be 16000".into());
            }
            if req.input.channels != 0 && req.input.channels != 1 {
                return Err("channels must be 1".into());
            }
            let wav = decode_base64(&req.input.audio_base64)?;
            app.stt.transcribe_wav(&wav)?
        }
        other => return Err(format!("unsupported input kind {other}")),
    };
    if transcript.is_empty() {
        return Ok(TurnResponse {
            transcript,
            reply: "I did not catch that. Hold Super for 4 seconds and try again.".into(),
            speak: true,
            actions: Vec::new(),
        });
    }
    let raw = match app.llm.complete(&transcript, &req.context.running_apps) {
        Ok(text) => text,
        Err(e) => {
            return Ok(TurnResponse {
                transcript,
                reply: format!("DankBot could not answer yet: {e}"),
                speak: true,
                actions: Vec::new(),
            });
        }
    };
    let (reply, speak, actions) = parse_model_reply(&raw);
    Ok(TurnResponse {
        transcript,
        reply,
        speak,
        actions,
    })
}

fn json_ok<T: serde::Serialize>(value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    json_status(200, value)
}

fn json_err(code: u16, message: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    json_status(code, &serde_json::json!({"error": message}))
}

fn json_status<T: serde::Serialize>(code: u16, value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    let mut response = Response::from_data(body).with_status_code(StatusCode(code));
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
        response.add_header(header);
    }
    response
}
