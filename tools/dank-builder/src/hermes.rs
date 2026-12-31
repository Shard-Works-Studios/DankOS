use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};

pub const PINNED_COMMIT: &str = "d8778557d325ba4ad5c7da02ec9717c7e7b72e66";
pub const PINNED_TAG: &str = "v1.1.2";

pub fn hermes_bin() -> PathBuf {
    if let Ok(path) = std::env::var("DANKBUILDER_HERMES") {
        return PathBuf::from(path);
    }
    let packaged = PathBuf::from("/opt/dankos/hermes/bin/hermes");
    if packaged.exists() {
        return packaged;
    }
    PathBuf::from("/usr/bin/dank-builder-hermes")
}

pub struct AcpClient {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<std::process::ChildStdout>,
    next_id: u64,
}

impl AcpClient {
    pub fn start() -> Result<Self, String> {
        let bin = hermes_bin();
        let mut child = Command::new(&bin)
            .arg("acp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("HERMES_HOME", crate::paths::hermes_home())
            .spawn()
            .map_err(|e| format!("could not start Hermes ACP ({}): {e}", bin.display()))?;
        let stdin = child.stdin.take().ok_or("Hermes ACP stdin missing")?;
        let stdout = child.stdout.take().ok_or("Hermes ACP stdout missing")?;
        let mut client = Self {
            child,
            stdin,
            reader: BufReader::new(stdout),
            next_id: 1,
        };
        client.request(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": {},
                "clientInfo": {"name": "dank-builder", "version": crate::VERSION}
            }),
        )?;
        Ok(client)
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.stdin, "{message}").map_err(|e| e.to_string())?;
        self.stdin.flush().map_err(|e| e.to_string())?;
        loop {
            let mut line = String::new();
            let n = self
                .reader
                .read_line(&mut line)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("Hermes ACP closed".into());
            }
            let value: Value = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
            if value.get("id") == Some(&json!(id)) {
                if let Some(error) = value.get("error") {
                    return Err(error.to_string());
                }
                return Ok(value.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }

    pub fn new_session(&mut self, cwd: &str) -> Result<String, String> {
        let result = self.request("session/new", json!({"cwd": cwd, "mcpServers": []}))?;
        result
            .get("sessionId")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| "Hermes did not return a session id".into())
    }

    pub fn prompt(&mut self, session_id: &str, text: &str) -> Result<String, String> {
        let result = self.request(
            "session/prompt",
            json!({"sessionId": session_id, "prompt": [{"type": "text", "text": text}]}),
        )?;
        Ok(extract_text(&result))
    }

    pub fn compress(&mut self, session_id: &str) -> Result<String, String> {
        self.prompt(session_id, "/compress")
    }
}

impl Drop for AcpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn extract_text(result: &Value) -> String {
    if let Some(text) = result.get("text").and_then(|v| v.as_str()) {
        return text.to_string();
    }
    result.to_string()
}

pub fn default_config(model: &str) -> String {
    format!(
        r#"model:
  default: "{model}"
  provider: custom
  base_url: "http://127.0.0.1:11434/v1"
  context_length: 64000
compression:
  enabled: true
  progress_notices: false
agent:
  disabled_toolsets: [computer_use, browser, cron, messaging]
platform_toolsets:
  acp: [file, terminal, memory, skills, filesystem, terminal, desktop]
"#
    )
}

pub fn merge_managed_config(existing: &str, model: &str) -> String {
    if existing.contains("provider: custom") && existing.contains("127.0.0.1:11434") {
        existing.to_string()
    } else if existing.trim().is_empty() {
        default_config(model)
    } else {
        format!("{existing}\n{}", default_config(model))
    }
}
