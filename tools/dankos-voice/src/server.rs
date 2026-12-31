use crate::llm::ChatModel;
use crate::protocol::{
    decode_base64, health, parse_model_reply, TurnRequest, TurnResponse, PROTOCOL,
};
use crate::stt::SpeechToText;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub struct App {
    pub stt: Arc<dyn SpeechToText>,
    pub llm: Arc<dyn ChatModel>,
    pub ready: Arc<AtomicBool>,
}

pub fn serve(listen: &str, app: App) -> Result<(), String> {
    let server = Server::http(listen).map_err(|e| format!("listen {listen}: {e}"))?;
    eprintln!("dankos-voice: listening on http://{listen}");
    for request in server.incoming_requests() {
        handle(request, &app);
    }
    Ok(())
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
            reply: "I did not catch that. Hold Super and try again.".into(),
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
