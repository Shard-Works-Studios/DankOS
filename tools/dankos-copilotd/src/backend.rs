//! DankBot protocol client (see protocol.md).
//! http:// goes straight over TCP; https:// is handed to the system `curl`.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Serialize)]
pub struct TurnRequest {
    pub protocol: &'static str,
    pub input: AudioInput,
    pub context: Context,
}

#[derive(Serialize)]
pub struct AudioInput {
    pub kind: &'static str,
    pub format: &'static str,
    pub sample_rate: u32,
    pub channels: u8,
    pub audio_base64: String,
}

#[derive(Serialize, Default)]
pub struct Context {
    /// Names of running apps (from /proc), so the bot knows what is open.
    pub running_apps: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct TurnResponse {
    #[serde(default)]
    pub transcript: String,
    #[serde(default)]
    pub reply: String,
    #[serde(default)]
    pub actions: Vec<Action>,
}

#[derive(Debug, Deserialize)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    /// "safe" (run it), "confirm" (ask Matt first), anything else is refused.
    #[serde(default)]
    pub tier: String,
}

pub fn send_turn(url: &str, token: &str, req: &TurnRequest) -> Result<TurnResponse, String> {
    let body = serde_json::to_vec(req).map_err(|e| e.to_string())?;
    let endpoint = format!("{}/v1/turn", url.trim_end_matches('/'));
    let raw = if endpoint.starts_with("https://") {
        post_curl(&endpoint, token, &body)?
    } else {
        post_http(&endpoint, token, &body)?
    };
    serde_json::from_slice(&raw).map_err(|e| format!("bad response: {e}"))
}

fn post_http(url: &str, token: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("url must start with http:// or https://")?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let host_port = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:80")
    };
    let addr = host_port
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("cannot resolve host")?;
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(60))).ok();
    let host = host_port.as_str();
    let auth = if token.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {token}\r\n")
    };
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|e| e.to_string())?;
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).map_err(|e| e.to_string())?;
    let split = resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("malformed HTTP response")?;
    let status = String::from_utf8_lossy(&resp[..split]);
    if !status.starts_with("HTTP/1.1 200") && !status.starts_with("HTTP/1.0 200") {
        return Err(format!(
            "server error: {}",
            status.lines().next().unwrap_or("")
        ));
    }
    Ok(resp[split + 4..].to_vec())
}

fn post_curl(url: &str, token: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-sS",
        "--fail",
        "-m",
        "60",
        "-H",
        "Content-Type: application/json",
        "--data-binary",
        "@-",
    ]);
    if !token.is_empty() {
        cmd.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    cmd.arg(url);
    let out = run_with_stdin(cmd, body).map_err(|e| e.to_string())?;
    Ok(out)
}

fn run_with_stdin(mut cmd: std::process::Command, input: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::process::Stdio;
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    child.stdin.take().unwrap().write_all(input)?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(std::io::Error::other("curl failed"));
    }
    Ok(out.stdout)
}

/// Minimal standard base64 encoder (avoids an extra dependency).
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn base64_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn posts_turn_and_parses_actions() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            // Read headers, then the full body (closing early would reset the client).
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            let split = loop {
                let n = s.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i;
                }
            };
            let head = String::from_utf8_lossy(&data[..split]).to_string();
            let len: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("Content-Length: "))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            while data.len() < split + 4 + len {
                let n = s.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
            }
            let req = String::from_utf8_lossy(&data).to_string();
            let body = r#"{"transcript":"open spawn","reply":"Opening Spawn.","actions":[{"type":"launch_app","target":"spawn","tier":"safe"}]}"#;
            write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
            req
        });
        let req = TurnRequest {
            protocol: "dankbot/1",
            input: AudioInput {
                kind: "audio",
                format: "wav",
                sample_rate: 16000,
                channels: 1,
                audio_base64: base64(b"RIFF"),
            },
            context: Context::default(),
        };
        let resp = send_turn(&format!("http://127.0.0.1:{port}"), "secret", &req).unwrap();
        let sent = server.join().unwrap();
        assert!(sent.starts_with("POST /v1/turn HTTP/1.1"));
        assert!(sent.contains("Authorization: Bearer secret"));
        assert_eq!(resp.transcript, "open spawn");
        assert_eq!(resp.actions[0].kind, "launch_app");
        assert_eq!(resp.actions[0].tier, "safe");
    }
}
