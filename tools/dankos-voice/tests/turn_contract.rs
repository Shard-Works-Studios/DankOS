use dankos_voice::llm::ChatModel;
use dankos_voice::protocol::{decode_base64, TurnResponse};
use dankos_voice::server::{handle_turn, serve_with_idle, App};
use dankos_voice::stt::SpeechToText;
use hound::{SampleFormat, WavSpec, WavWriter};
use std::io::{Cursor, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

struct FixedStt {
    text: String,
}

impl SpeechToText for FixedStt {
    fn transcribe_wav(&self, _wav: &[u8]) -> Result<String, String> {
        Ok(self.text.clone())
    }
}

struct FixedChat {
    reply: String,
}

impl ChatModel for FixedChat {
    fn complete(&self, _transcript: &str, _running_apps: &[String]) -> Result<String, String> {
        Ok(self.reply.clone())
    }
}

fn pcm_s16le_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let spec = WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::new(&mut cursor, spec).unwrap();
        for s in samples {
            writer.write_sample(*s).unwrap();
        }
        writer.finalize().unwrap();
    }
    cursor.into_inner()
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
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

fn mock_app() -> App {
    App {
        stt: Arc::new(FixedStt {
            text: "open spawn".into(),
        }),
        llm: Arc::new(FixedChat {
            reply: r#"{"reply":"Opening Spawn.","speak":true,"actions":[{"type":"launch_app","target":"spawn-desktop","tier":"safe"}]}"#.into(),
        }),
        ready: Arc::new(AtomicBool::new(true)),
    }
}

#[test]
fn handle_turn_audio_matches_contract() {
    let wav = pcm_s16le_wav(&[0, 100, -100, 0], 16_000);
    let body = serde_json::json!({
        "protocol": "dankbot/1",
        "input": {
            "kind": "audio",
            "format": "wav",
            "sample_rate": 16000,
            "channels": 1,
            "audio_base64": b64(&wav)
        },
        "context": { "running_apps": ["brave"] }
    });
    let resp = handle_turn(body.to_string().as_bytes(), &mock_app()).unwrap();
    assert_eq!(resp.transcript, "open spawn");
    assert_eq!(resp.reply, "Opening Spawn.");
    assert!(resp.speak);
    assert_eq!(resp.actions[0].kind, "launch_app");
    assert_eq!(resp.actions[0].target, "spawn-desktop");
    assert_eq!(resp.actions[0].tier, "safe");
}

#[test]
fn handle_turn_text_input() {
    let body = serde_json::json!({
        "protocol": "dankbot/1",
        "input": { "kind": "text", "text": "hello" },
        "context": { "running_apps": [] }
    });
    let resp = handle_turn(body.to_string().as_bytes(), &mock_app()).unwrap();
    assert_eq!(resp.transcript, "hello");
    assert_eq!(resp.reply, "Opening Spawn.");
}

#[test]
fn rejects_unknown_protocol() {
    let body = serde_json::json!({
        "protocol": "dankbot/0",
        "input": { "kind": "text", "text": "hello" }
    });
    let err = handle_turn(body.to_string().as_bytes(), &mock_app()).unwrap_err();
    assert!(err.contains("unsupported protocol"));
}

#[test]
fn http_health_and_turn_contract() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let listen = format!("127.0.0.1:{port}");
    let listen_thread = listen.clone();
    thread::spawn(move || {
        let _ = serve_with_idle(&listen_thread, mock_app(), 0);
    });
    wait_health(port);

    let health = http_get(port, "/v1/health");
    assert!(health.contains("\"ok\":true") || health.contains("\"ok\": true"));
    assert!(health.contains("dankbot/1"));

    let wav = pcm_s16le_wav(&[0; 160], 16_000);
    let payload = serde_json::json!({
        "protocol": "dankbot/1",
        "input": {
            "kind": "audio",
            "format": "wav",
            "sample_rate": 16000,
            "channels": 1,
            "audio_base64": b64(&wav)
        },
        "context": { "running_apps": ["konsole"] }
    })
    .to_string();
    let raw = http_post(port, "/v1/turn", &payload);
    let json_start = raw.find('{').unwrap();
    let resp: TurnResponse = serde_json::from_str(&raw[json_start..]).unwrap();
    assert_eq!(resp.transcript, "open spawn");
    assert_eq!(resp.reply, "Opening Spawn.");
    assert_eq!(resp.actions[0].kind, "launch_app");
    let _ = decode_base64("YQ==").unwrap();
}

#[test]
fn server_exits_after_idle() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let listen = format!("127.0.0.1:{port}");
    let started = std::time::Instant::now();
    serve_with_idle(&listen, mock_app(), 1).unwrap();
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert!(started.elapsed() < Duration::from_secs(5));
}

fn wait_health(port: u16) {
    for _ in 0..50 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("server did not start");
}

fn http_get(port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut buf = String::new();
    stream.read_to_string(&mut buf).unwrap();
    buf
}

fn http_post(port: u16, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut buf = String::new();
    stream.read_to_string(&mut buf).unwrap();
    buf
}
