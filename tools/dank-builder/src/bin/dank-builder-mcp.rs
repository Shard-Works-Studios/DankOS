use dank_builder::actions::{parse_action, ActionResult};
use dank_builder::mcp::{default_offbrand_profile_dir, default_servers, resolve_offbrand_studio_endpoint};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn main() {
    if let Err(e) = run() {
        eprintln!("dank-builder-mcp: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "terminal".into());
    if mode == "list" {
        println!("{}", serde_json::to_string(&default_servers()).unwrap());
        return Ok(());
    }
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        let response = handle(&mode, &request);
        writeln!(stdout, "{response}").map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn forward_offbrand(request: &Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let ep = match resolve_offbrand_studio_endpoint(&default_offbrand_profile_dir()) {
        Ok(ep) => ep,
        Err(err) => {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32001, "message": err}
            });
        }
    };
    let body = request.to_string();
    let addr = format!("{}:{}", ep.host, ep.port);
    let mut stream = match std::net::TcpStream::connect(&addr) {
        Ok(s) => s,
        Err(err) => {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32002, "message": format!("connect {addr}: {err}")}
            });
        }
    };
    let req = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        ep.path,
        addr,
        ep.token,
        body.len(),
        body
    );
    if let Err(err) = stream.write_all(req.as_bytes()) {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32003, "message": err.to_string()}
        });
    }
    let mut resp = String::new();
    if let Err(err) = std::io::Read::read_to_string(&mut stream, &mut resp) {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32004, "message": err.to_string()}
        });
    }
    let payload = resp
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or(&resp);
    serde_json::from_str(payload).unwrap_or_else(|_| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32005, "message": "invalid JSON from Off-Brand Studio"}
        })
    })
}

fn handle(mode: &str, request: &Value) -> Value {
    if mode == "off-brand-studio" {
        return forward_offbrand(request);
    }
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "serverInfo": {"name": format!("dank-builder-{mode}"), "version": dank_builder::VERSION},
                "capabilities": {"tools": {}}
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {"tools": tools_for(mode)}
        }),
        "tools/call" => {
            let result = call_tool(mode, request.get("params").unwrap_or(&Value::Null));
            json!({"jsonrpc": "2.0", "id": id, "result": result})
        }
        _ => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
    }
}

fn tools_for(mode: &str) -> Vec<Value> {
    match mode {
        "desktop" => vec![
            tool("dankbuilder_screenshot", "Capture the current screen"),
            tool("dankbuilder_look_at_screen", "Describe the current screen"),
            tool("dankbuilder_click", "Click a normalized point"),
            tool("dankbuilder_stop", "Stop screen control"),
        ],
        "filesystem" => vec![tool("read_file", "Read a file under home")],
        "git" => vec![tool("git_status", "Show git status")],
        "fetch" => vec![tool("fetch", "Fetch a public URL")],
        _ => vec![tool("shell", "Run a command through Dank Builder")],
    }
}

fn tool(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": {}}
    })
}

fn call_tool(mode: &str, params: &Value) -> Value {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    if mode == "fetch" {
        let url = params
            .pointer("/arguments/url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if blocked_url(url) {
            return json!({"content": [{"type": "text", "text": "blocked private address"}], "isError": true});
        }
    }
    if name == "shell" || mode == "terminal" {
        let command = params
            .pointer("/arguments/command")
            .and_then(|v| v.as_str())
            .unwrap_or("pwd");
        let action = parse_action(&json!({
            "type": "shell",
            "turn_id": "mcp",
            "command": command,
            "cwd": dank_builder::paths::home_dir().display().to_string(),
            "timeout_s": 30
        }));
        match action {
            Ok(action) => {
                let risk = dank_builder::safety::Gate::default().classify(&action);
                return json!({
                    "content": [{"type": "text", "text": format!("{risk:?}")}],
                    "structuredContent": ActionResult {
                        ok: true,
                        exit_code: 0,
                        stdout: String::new(),
                        stderr: String::new(),
                        frame_id: String::new(),
                        summary: format!("{risk:?}")
                    }
                });
            }
            Err(e) => {
                return json!({"content": [{"type": "text", "text": e}], "isError": true});
            }
        }
    }
    json!({"content": [{"type": "text", "text": format!("{mode}:{name}")}]})
}

fn blocked_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("127.0.0.1")
        || lower.contains("localhost")
        || lower.contains("192.168.")
        || lower.contains("10.")
        || lower.contains("169.254.")
        || lower.contains("[::1]")
}
