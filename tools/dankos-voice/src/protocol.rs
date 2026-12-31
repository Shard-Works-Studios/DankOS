use serde::{Deserialize, Serialize};

pub const PROTOCOL: &str = "dankbot/1";

#[derive(Debug, Deserialize)]
pub struct TurnRequest {
    #[serde(default)]
    pub protocol: String,
    pub input: TurnInput,
    #[serde(default)]
    pub context: TurnContext,
}

#[derive(Debug, Deserialize)]
pub struct TurnInput {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub sample_rate: u32,
    #[serde(default)]
    pub channels: u8,
    #[serde(default)]
    pub audio_base64: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct TurnContext {
    #[serde(default)]
    pub running_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub tier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TurnResponse {
    pub transcript: String,
    pub reply: String,
    #[serde(default = "default_speak")]
    pub speak: bool,
    #[serde(default)]
    pub actions: Vec<Action>,
}

fn default_speak() -> bool {
    true
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub ok: bool,
    pub name: &'static str,
    pub protocol: &'static str,
    pub ready: bool,
}

#[derive(Debug, Deserialize)]
struct ModelReply {
    #[serde(default)]
    reply: String,
    #[serde(default = "default_speak")]
    speak: bool,
    #[serde(default)]
    actions: Vec<Action>,
}

pub fn health(ready: bool) -> HealthResponse {
    HealthResponse {
        ok: true,
        name: "dankbot",
        protocol: PROTOCOL,
        ready,
    }
}

pub fn parse_model_reply(raw: &str) -> (String, bool, Vec<Action>) {
    let trimmed = extract_json_object(raw).unwrap_or(raw).trim();
    if let Ok(parsed) = serde_json::from_str::<ModelReply>(trimmed) {
        let reply = if parsed.reply.trim().is_empty() {
            raw.trim().to_string()
        } else {
            parsed.reply
        };
        return (reply, parsed.speak, sanitize_actions(parsed.actions));
    }
    if let Some(reply) = loose_reply_field(trimmed) {
        return (reply, true, Vec::new());
    }
    (raw.trim().to_string(), true, Vec::new())
}

fn loose_reply_field(object: &str) -> Option<String> {
    if !object.starts_with('{') {
        return None;
    }
    let key = object.find("\"reply\"")?;
    let rest = object[key + 7..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    let body = rest.strip_prefix('"')?;
    let mut reply = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return (!reply.trim().is_empty()).then_some(reply),
            '\\' => match chars.next()? {
                'n' => reply.push('\n'),
                't' => reply.push('\t'),
                other => reply.push(other),
            },
            _ => reply.push(c),
        }
    }
    None
}

fn extract_json_object(raw: &str) -> Option<&str> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end > start {
        Some(&raw[start..=end])
    } else {
        None
    }
}

fn sanitize_actions(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|a| !a.kind.trim().is_empty())
        .map(|mut a| {
            if a.tier.trim().is_empty() {
                a.tier = default_tier(&a.kind).to_string();
            }
            a
        })
        .collect()
}

fn default_tier(kind: &str) -> &'static str {
    match kind {
        "launch_app" | "open_url" | "focus_window" | "tile_window" => "safe",
        _ => "confirm",
    }
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("invalid base64".into()),
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("invalid base64 length".into());
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let n = (val(chunk[0])? as u32) << 18
            | (val(chunk[1])? as u32) << 12
            | (if chunk[2] == b'=' {
                0
            } else {
                val(chunk[2])? as u32
            }) << 6
            | (if chunk[3] == b'=' {
                0
            } else {
                val(chunk[3])? as u32
            });
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_reply_and_fills_safe_tier() {
        let (reply, speak, actions) = parse_model_reply(
            "```json\n{\"reply\":\"Opening Spawn.\",\"speak\":true,\"actions\":[{\"type\":\"launch_app\",\"target\":\"spawn-desktop\"}]}\n```",
        );
        assert_eq!(reply, "Opening Spawn.");
        assert!(speak);
        assert_eq!(actions[0].kind, "launch_app");
        assert_eq!(actions[0].tier, "safe");
    }

    #[test]
    fn malformed_json_reply_field_is_extracted() {
        let (reply, speak, actions) =
            parse_model_reply(r#"{"reply":"2+2 equals 4.","speak":true,"actions:[]}"#);
        assert_eq!(reply, "2+2 equals 4.");
        assert!(speak);
        assert!(actions.is_empty());
    }

    #[test]
    fn plain_text_becomes_reply() {
        let (reply, speak, actions) = parse_model_reply("Hello from DankBot.");
        assert_eq!(reply, "Hello from DankBot.");
        assert!(speak);
        assert!(actions.is_empty());
    }

    #[test]
    fn base64_roundtrip_vectors() {
        assert_eq!(decode_base64("").unwrap(), b"");
        assert_eq!(decode_base64("Zg==").unwrap(), b"f");
        assert_eq!(decode_base64("Zm8=").unwrap(), b"fo");
        assert_eq!(decode_base64("Zm9v").unwrap(), b"foo");
        assert_eq!(decode_base64("Zm9vYmFy").unwrap(), b"foobar");
    }
}
