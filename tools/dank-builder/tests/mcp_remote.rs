use dank_builder::bot_connect::{cloud_bot_link, local_bot_link};
use dank_builder::mcp::{load_or_create_mcp_token, query_token};
use dank_builder::remote::{handle_mcp, BotState};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

static STATE_LOCK: Mutex<()> = Mutex::new(());

fn with_state<T>(f: impl FnOnce() -> T) -> T {
    let _guard = STATE_LOCK.lock().unwrap();
    let tmp = std::env::temp_dir().join(format!(
        "dank-builder-mcp-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&tmp).unwrap();
    std::env::set_var("XDG_STATE_HOME", &tmp);
    let out = f();
    let _ = std::fs::remove_dir_all(&tmp);
    out
}

#[test]
fn connect_links_carry_the_query_token() {
    let local = local_bot_link(8780, "abc");
    assert_eq!(local, "http://127.0.0.1:8780/mcp?token=abc");
    let cloud = cloud_bot_link("https://dank.tailnet.ts.net", "abc");
    assert_eq!(cloud, "https://dank.tailnet.ts.net/mcp?token=abc");
    assert_eq!(query_token("token=abc").as_deref(), Some("abc"));
}

#[test]
fn wrong_token_is_rejected_and_right_token_is_accepted() {
    with_state(|| {
        let token = load_or_create_mcp_token().unwrap();
        let mut state = BotState::default();
        let body = br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let missing = handle_mcp(
            "POST",
            "/mcp",
            Some("127.0.0.1:8780"),
            None,
            None,
            body,
            &mut state,
        );
        let wrong = handle_mcp(
            "POST",
            "/mcp?token=not-the-token",
            Some("127.0.0.1:8780"),
            None,
            None,
            body,
            &mut state,
        );
        let right = handle_mcp(
            "POST",
            &format!("/mcp?token={token}"),
            Some("127.0.0.1:8780"),
            None,
            None,
            body,
            &mut state,
        );
        let bearer = handle_mcp(
            "POST",
            "/mcp",
            Some("dank.tailnet.ts.net"),
            Some("https://grok.com"),
            Some(&format!("Bearer {token}")),
            body,
            &mut state,
        );
        assert_eq!(missing.status, 401);
        assert_eq!(wrong.status, 401);
        assert_eq!(right.status, 200);
        assert_eq!(bearer.status, 200);
    });
}

#[test]
fn wake_up_turns_the_bot_on() {
    with_state(|| {
        let token = load_or_create_mcp_token().unwrap();
        let mut state = BotState::default();
        let asleep = handle_mcp(
            "POST",
            &format!("/mcp?token={token}"),
            Some("127.0.0.1"),
            None,
            None,
            br#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"speak_bot","arguments":{"text":"hello"}}}"#,
            &mut state,
        );
        let asleep_json: serde_json::Value = serde_json::from_slice(&asleep.body).unwrap();
        assert_eq!(asleep_json["result"]["isError"], true);
        let woke = handle_mcp(
            "POST",
            &format!("/mcp?token={token}"),
            Some("127.0.0.1"),
            None,
            None,
            br#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"set_bot_awake","arguments":{"awake":true}}}"#,
            &mut state,
        );
        let woke_json: serde_json::Value = serde_json::from_slice(&woke.body).unwrap();
        assert_eq!(woke.status, 200);
        assert_eq!(woke_json["result"]["isError"], false);
        assert!(state.awake);
        let status = handle_mcp(
            "POST",
            "/mcp",
            Some("127.0.0.1"),
            None,
            Some(&format!("Bearer {token}")),
            br#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_bot_status","arguments":{}}}"#,
            &mut state,
        );
        let status_json: serde_json::Value = serde_json::from_slice(&status.body).unwrap();
        let text = status_json["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        assert!(text.contains("\"awake\":true"));
    });
}

#[test]
fn live_server_rejects_bad_token_and_wakes() {
    let tmp = std::env::temp_dir().join(format!("dank-builder-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_dank-builder-backend"))
        .arg("--mcp-remote")
        .env("XDG_STATE_HOME", &tmp)
        .env("DANK_BUILDER_MCP_LISTEN", format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let token_path = tmp.join("dankos/dankbuilder/mcp-token");
    let mut token = String::new();
    for _ in 0..50 {
        if let Ok(text) = std::fs::read_to_string(&token_path) {
            token = text.trim().to_string();
            if token.len() >= 32 && TcpStream::connect(("127.0.0.1", port)).is_ok() {
                break;
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(token.len() >= 32, "token file was not created");
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    assert_eq!(post(port, "/mcp?token=wrong", None, body).0, 401);
    assert_eq!(
        post(port, &format!("/mcp?token={token}"), None, body).0,
        200
    );
    let wake = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"set_bot_awake","arguments":{"awake":true}}}"#;
    let (code, reply) = post(port, &format!("/mcp?token={token}"), None, wake);
    assert_eq!(code, 200);
    assert!(reply.contains("\"awake\":true") || reply.contains("\\\"awake\\\":true"));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&tmp);
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn post(port: u16, path: &str, bearer: Option<&str>, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(token) = bearer {
        req.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    stream.write_all(req.as_bytes()).unwrap();
    let mut buf = String::new();
    stream.read_to_string(&mut buf).unwrap();
    let status = buf
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, buf)
}
