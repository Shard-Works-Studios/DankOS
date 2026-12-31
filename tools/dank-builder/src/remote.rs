use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const PROTOCOL: &str = "2025-03-26";
const SERVER_NAME: &str = "Dank Builder";

#[derive(Debug, Clone, Default)]
pub struct BotState {
    pub awake: bool,
    pub line: String,
    pub client: String,
}

pub struct McpReply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

pub fn awake_path() -> PathBuf {
    crate::paths::builder_state().join("bot-awake")
}

pub fn load_awake() -> bool {
    fs::read_to_string(awake_path())
        .map(|text| text.trim() == "1")
        .unwrap_or(false)
}

pub fn save_awake(awake: bool) -> Result<(), String> {
    crate::paths::ensure_private_dir(&crate::paths::builder_state()).map_err(|e| e.to_string())?;
    fs::write(awake_path(), if awake { "1" } else { "0" }).map_err(|e| e.to_string())
}

pub fn handle_mcp(
    method: &str,
    url: &str,
    host: Option<&str>,
    origin: Option<&str>,
    authorization: Option<&str>,
    body: &[u8],
    state: &mut BotState,
) -> McpReply {
    let path = url.split('?').next().unwrap_or(url).trim_end_matches('/');
    let query = url.split_once('?').map(|(_, q)| q).unwrap_or("");
    if path != "/mcp" && path != "/health" {
        return text(404, "not found");
    }
    if path == "/health" {
        return json_reply(200, &json!({"ok": true, "server": SERVER_NAME}));
    }
    if let Some(host) = host {
        if !crate::mcp::host_allowed(host) {
            return text(403, "Forbidden");
        }
    }
    if method == "OPTIONS" {
        return McpReply {
            status: 204,
            content_type: "text/plain",
            body: Vec::new(),
        };
    }
    if !crate::mcp::origin_allowed(origin, host) {
        return text(403, "Forbidden");
    }
    let query_token = crate::mcp::query_token(query);
    if crate::mcp::authorize_request(authorization, query_token.as_deref()).is_err() {
        return text(401, "Unauthorized");
    }
    if method == "GET" {
        return json_reply(
            200,
            &json!({
                "ok": true,
                "server": SERVER_NAME,
                "version": crate::VERSION,
                "transport": "http",
            }),
        );
    }
    if method != "POST" {
        return text(405, "POST /mcp");
    }
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(_) => return json_reply(200, &rpc_error(Value::Null, -32700, "Parse error")),
    };
    if parsed.get("id").is_none() {
        return McpReply {
            status: 202,
            content_type: "text/plain",
            body: Vec::new(),
        };
    }
    json_reply(200, &dispatch(&parsed, state))
}

fn dispatch(message: &Value, state: &mut BotState) -> Value {
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let params = message.get("params").cloned().unwrap_or(json!({}));
    let result = match method {
        "initialize" => {
            let name = params
                .pointer("/clientInfo/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            state.client = if name.is_empty() {
                "Connected Bot".into()
            } else {
                name.to_string()
            };
            Ok(initialize_result(&params))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_list() })),
        "tools/call" => call_tool(state, &params),
        "" => Err((-32600, "Invalid Request".into())),
        other => Err((-32601, format!("Method not found: {other}"))),
    };
    match result {
        Ok(value) => json!({ "jsonrpc": "2.0", "id": id, "result": value }),
        Err((code, message)) => rpc_error(id, code, &message),
    }
}

fn initialize_result(params: &Value) -> Value {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(PROTOCOL);
    let protocol = match requested {
        "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25" => requested,
        _ => PROTOCOL,
    };
    json!({
        "protocolVersion": protocol,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": SERVER_NAME, "version": crate::VERSION },
    })
}

fn tool_list() -> Vec<Value> {
    vec![
        tool("get_bot_status", "Show whether Dank Builder is awake"),
        tool("set_bot_awake", "Wake or sleep Dank Builder"),
        tool("speak_bot", "Speak a short line after the bot is awake"),
        tool("dankbuilder_chat", "Send Dank Builder a message"),
        tool("dankbuilder_screenshot", "Capture the current screen"),
    ]
}

fn tool(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": {} }
    })
}

fn call_tool(state: &mut BotState, params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "tools/call needs a tool name.".into()))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let outcome = match name {
        "get_bot_status" => status_json(state),
        "set_bot_awake" => {
            let awake = args
                .get("awake")
                .and_then(Value::as_bool)
                .ok_or((-32602, "Missing awake.".into()))?;
            state.awake = awake;
            let _ = save_awake(awake);
            status_json(state)
        }
        "speak_bot" => {
            if !state.awake && !load_awake() {
                return Ok(tool_error(
                    "The bot is asleep. Wake the bot before playback.",
                ));
            }
            state.awake = true;
            let text = args
                .get("text")
                .or_else(|| args.get("line"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_control())
                .take(240)
                .collect::<String>();
            if text.trim().is_empty() {
                return Err((-32602, "speak_bot needs text.".into()));
            }
            state.line = text;
            status_json(state)
        }
        "dankbuilder_chat" => {
            if !state.awake && !load_awake() {
                return Ok(tool_error("The bot is asleep. Wake the bot before chat."));
            }
            state.awake = true;
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            json!({ "reply": format!("Dank Builder heard: {text}") })
        }
        "dankbuilder_screenshot" => {
            if !state.awake && !load_awake() {
                return Ok(tool_error(
                    "The bot is asleep. Wake the bot before screen capture.",
                ));
            }
            json!({ "ok": true, "note": "Screen capture uses the local confirmation gate." })
        }
        other => return Err((-32601, format!("Unknown tool {other}."))),
    };
    Ok(json!({
        "content": [{ "type": "text", "text": outcome.to_string() }],
        "isError": false,
        "structuredContent": outcome,
    }))
}

fn status_json(state: &BotState) -> Value {
    json!({
        "awake": state.awake || load_awake(),
        "line": state.line,
        "client": state.client,
    })
}

fn tool_error(message: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
    })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn json_reply(status: u16, value: &Value) -> McpReply {
    McpReply {
        status,
        content_type: "application/json",
        body: serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec()),
    }
}

fn text(status: u16, body: &str) -> McpReply {
    McpReply {
        status,
        content_type: "text/plain",
        body: body.as_bytes().to_vec(),
    }
}
