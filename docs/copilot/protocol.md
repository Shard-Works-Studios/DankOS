# DankBot protocol v1 (DankOS Copilot <-> DankBot)

Simple HTTP + JSON. One request per voice clip. Works the same for LAN, cloud, and local bots.

## Auth
`Authorization: Bearer <token>`. The desktop reads the token from `token_file` (default `~/.config/dankos/copilot.token`), never from the config itself.
LAN: bind the server to the LAN/Tailscale interface only. Use Tailscale (encrypted) when not on the home network.

## Health check
`GET /v1/health` returns `{"ok": true, "name": "dankbot", "protocol": "dankbot/1"}`

## Voice turn
`POST /v1/turn`

Request:
```json
{
  "protocol": "dankbot/1",
  "input": {
    "kind": "audio",
    "format": "wav",
    "sample_rate": 16000,
    "channels": 1,
    "audio_base64": "UklGR..."
  },
  "context": {
    "running_apps": ["brave", "konsole", "steam"]
  }
}
```

- `input.kind` may also be `"text"` with a `"text"` field, for typed requests or when speech-to-text runs on the desktop.
- `context` is lightweight. **No screenshot is sent unless Matt explicitly asks for one** (future `"screenshot"` field, only filled on request). Active window title needs the KWin script bridge (later).

Response:
```json
{
  "transcript": "open Spawn and go into Shardscape",
  "reply": "Opening Spawn and loading Shardscape.",
  "speak": true,
  "actions": [
    {"type": "launch_app", "target": "spawn-desktop", "tier": "safe"},
    {"type": "open_url", "target": "https://www.spawn.co/...", "tier": "safe"}
  ]
}
```

### Action types
| type | target | default tier |
|---|---|---|
| `launch_app` | .desktop id, e.g. `spawn-desktop`, `org.kde.konsole` | safe |
| `open_url` | http(s) URL, opened in Brave | safe |
| `focus_window` | app id / window match | safe |
| `tile_window` | `left`, `right`, `top-left`, ... | safe |
| `install_package`, `change_setting`, `close_app`, `delete_file`, `deploy`, `run_command` | ... | confirm |

Rules: the desktop, not the bot, has the final say. A `safe` tier on an unknown or changing action is upgraded to **confirm**. Unknown tiers are refused. Deletes, deploys, releases, sends, and sudo always need Matt's explicit yes.

## Local dankos-voice server

DankOS ships `dankos-voice` on `127.0.0.1:8765`. It implements `GET /v1/health` and `POST /v1/turn`, transcribes WAV locally with Whisper, and sends the text to local Ollama. The local backend does not require a bearer token because the server binds to localhost only.

LAN and cloud bots can still speak the same protocol on port 8765.
