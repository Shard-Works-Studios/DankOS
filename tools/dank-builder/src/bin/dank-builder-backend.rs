use dank_builder::actions::{parse_action, Action};
use dank_builder::mcp::host_allowed;
use dank_builder::remote::{handle_mcp, load_awake, BotState};
use dank_builder::safety::{Gate, Risk};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

fn main() {
    if let Err(e) = run() {
        eprintln!("dank-builder-backend: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--mcp-remote") {
        return serve_mcp_remote();
    }
    serve_voice()
}

fn serve_voice() -> Result<(), String> {
    let listen = std::env::var("DANKOS_VOICE_LISTEN").unwrap_or_else(|_| "127.0.0.1:8765".into());
    let idle = std::env::var("DANKOS_VOICE_IDLE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    let server = if let Some(listener) = systemd_listener() {
        Server::from_listener(listener, None).map_err(|e| e.to_string())?
    } else {
        Server::http(&listen).map_err(|e| e.to_string())?
    };
    let gate = Arc::new(Mutex::new(Gate::default()));
    loop {
        match server.recv_timeout(Duration::from_secs(idle)) {
            Ok(Some(request)) => handle_voice(request, &gate),
            Ok(None) => {
                let _ = dank_builder::ollama::stop_managed();
                return Ok(());
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn handle_voice(mut request: Request, gate: &Arc<Mutex<Gate>>) {
    let url = request.url().to_string();
    let method = request.method().clone();
    if !host_ok(&request) {
        let _ = request.respond(json_status(403, &json!({"error": "invalid host"})));
        return;
    }
    let result = match (method, url.as_str()) {
        (Method::Get, "/v1/health") | (Method::Get, "/v1/health/") => json_status(
            200,
            &json!({"ok": true, "name": "dank-builder", "protocol": "dankbot/1", "ready": true}),
        ),
        (Method::Post, "/v1/turn") | (Method::Post, "/v1/turn/") => {
            let mut body = Vec::new();
            if request.as_reader().read_to_end(&mut body).is_err() {
                json_status(400, &json!({"error": "could not read body"}))
            } else {
                match handle_turn(&body, gate) {
                    Ok((code, value)) => json_status(code, &value),
                    Err(e) => json_status(400, &json!({"error": e})),
                }
            }
        }
        (Method::Post, "/v1/action") => {
            let mut body = Vec::new();
            let _ = request.as_reader().read_to_end(&mut body);
            match parse_action(&serde_json::from_slice(&body).unwrap_or(json!({}))) {
                Ok(action) => match action.validate() {
                    Ok(()) => {
                        let risk = gate.lock().unwrap().classify(&action);
                        json_status(200, &json!({"risk": format!("{risk:?}")}))
                    }
                    Err(e) => json_status(400, &json!({"error": e})),
                },
                Err(e) => json_status(400, &json!({"error": e})),
            }
        }
        _ => json_status(404, &json!({"error": "not found"})),
    };
    let _ = request.respond(result);
}

fn handle_turn(body: &[u8], gate: &Arc<Mutex<Gate>>) -> Result<(u16, serde_json::Value), String> {
    let req: serde_json::Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let async_mode = req.get("async").and_then(|v| v.as_bool()).unwrap_or(false);
    let text = req
        .pointer("/input/text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let transcript = dank_builder::vocab::normalize(&text);
    let conversation_id = req
        .get("conversation_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default")
        .to_string();
    if async_mode {
        return Ok((
            202,
            json!({
                "conversation_id": conversation_id,
                "turn_id": format!("t{}", chrono_like()),
                "transcript": transcript
            }),
        ));
    }
    let reply = if transcript.is_empty() {
        "I did not catch that. Hold Super and try again.".to_string()
    } else {
        format!("Dank Builder heard: {transcript}")
    };
    let _ = gate;
    Ok((
        200,
        json!({
            "transcript": transcript,
            "reply": reply,
            "speak": true,
            "actions": []
        }),
    ))
}

fn serve_mcp_remote() -> Result<(), String> {
    let _ = dank_builder::mcp::load_or_create_mcp_token()?;
    let listen =
        std::env::var("DANK_BUILDER_MCP_LISTEN").unwrap_or_else(|_| "127.0.0.1:8780".into());
    let server = if let Some(listener) = systemd_listener() {
        Server::from_listener(listener, None).map_err(|e| e.to_string())?
    } else {
        Server::http(&listen).map_err(|e| e.to_string())?
    };
    if remote_enabled() {
        std::thread::spawn(keep_funnel_up);
    }
    let state = Arc::new(Mutex::new(BotState {
        awake: load_awake(),
        ..BotState::default()
    }));
    loop {
        match server.recv() {
            Ok(request) => handle_mcp_request(request, &state),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn remote_enabled() -> bool {
    dank_builder::paths::builder_state()
        .join("mcp-remote.enabled")
        .exists()
        || std::env::var("DANK_BUILDER_MCP_REMOTE").ok().as_deref() == Some("1")
}

fn keep_funnel_up() {
    loop {
        if !remote_enabled() {
            dank_builder::funnel::stop_funnel();
            return;
        }
        if !dank_builder::funnel::funnel_alive() {
            let _ = dank_builder::funnel::start_funnel();
        }
        std::thread::sleep(Duration::from_secs(15));
    }
}

fn handle_mcp_request(mut request: Request, state: &Arc<Mutex<BotState>>) {
    let url = request.url().to_string();
    let method = request.method().as_str().to_string();
    let host = header_value(&request, "Host");
    let origin = header_value(&request, "Origin");
    let auth = header_value(&request, "Authorization");
    let mut body = Vec::new();
    let _ = request.as_reader().read_to_end(&mut body);
    let mut guard = state.lock().unwrap();
    guard.awake = load_awake() || guard.awake;
    let reply = handle_mcp(
        &method,
        &url,
        host.as_deref(),
        origin.as_deref(),
        auth.as_deref(),
        &body,
        &mut guard,
    );
    drop(guard);
    let _ = request.respond(mcp_response(reply, origin.as_deref()));
}

fn header_value(request: &Request, name: &'static str) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str().to_string())
}

fn mcp_response(
    reply: dank_builder::remote::McpReply,
    origin: Option<&str>,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut response = Response::from_data(reply.body).with_status_code(StatusCode(reply.status));
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], reply.content_type.as_bytes()) {
        response.add_header(header);
    }
    let allow_origin = origin
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("*");
    if let Ok(header) =
        Header::from_bytes(&b"Access-Control-Allow-Origin"[..], allow_origin.as_bytes())
    {
        response.add_header(header);
    }
    if let Ok(header) = Header::from_bytes(
        &b"Access-Control-Allow-Headers"[..],
        &b"Authorization, Content-Type, Accept, MCP-Protocol-Version, Mcp-Session-Id"[..],
    ) {
        response.add_header(header);
    }
    if let Ok(header) = Header::from_bytes(
        &b"Access-Control-Allow-Methods"[..],
        &b"GET, POST, OPTIONS"[..],
    ) {
        response.add_header(header);
    }
    response
}

fn host_ok(request: &Request) -> bool {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Host"))
        .map(|h| host_allowed(h.value.as_str()))
        .unwrap_or(true)
}

fn json_status(code: u16, value: &serde_json::Value) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    let mut response = Response::from_data(body).with_status_code(StatusCode(code));
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
        response.add_header(header);
    }
    response
}

fn systemd_listener() -> Option<std::net::TcpListener> {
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
    Some(unsafe { <std::net::TcpListener as std::os::fd::FromRawFd>::from_raw_fd(3) })
}

fn chrono_like() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[allow(dead_code)]
fn classify_for_test(action: &Action) -> Risk {
    Gate::default().classify(action)
}
