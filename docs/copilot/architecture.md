# DankOS Copilot: hold-Super OS copilot (design + starter code)

Status: staged design and a compiling starter daemon. **Not yet tested inside a live Plasma 6 Wayland session.** The repo at `/workspace/custom-gaming-os/repo/` was only read, never changed.

## 1. What Matt asked for (plain words)

- DankOS is built so **your agent is your OS copilot**, with **almost zero overhead**: no GPU/VRAM drag while gaming or doing production work.
- **Tap Super** (the Windows key): opens and closes the KDE app menu, exactly like normal.
- **Hold Super**: push-to-talk. You speak naturally to your bot, like `"open Spawn and go into Shardscape"`. No rigid commands.
- Same hold-Super feel for **3 plug-and-play bots**:
  1. **LAN / self-hosted DankBot** (for example on the RTX 2080 Ti laptop, over home LAN or Tailscale). True 0% GPU/VRAM hit on the gaming PC.
  2. **Cloud bot**. 0% local GPU hit.
  3. **Optional on-device local AI**. Unloads VRAM when idle and auto-pauses while a fullscreen game, Steam/Gamescope, Blender, or OBS is active.

## 2. Tap vs hold on KDE Plasma 6 Wayland: recommendation

**Recommended: a tiny read-only `evdev` listener in Rust (`dankos-copilotd`), plus one virtual `uinput` keyboard used only to cancel the menu after a hold.**

### How KDE decides "tap Super"
Checked in KDE's own source (`kglobalacceld` `src/globalshortcutsregistry.cpp`, `KWin` `src/input.cpp`, master as of Dec 24, 2026):

- When Super goes **down alone**, KDE enters a "pressing modifier only" state and does nothing yet.
- When Super goes **up** and it is still in that state, KDE fires the modifier-only shortcut (the app menu). So the menu toggles **on release**.
- If **any other non-modifier key is pressed** in between, the state resets to normal, so releasing Super does **not** open the menu.
- A **mouse button press** also resets it (`pointerPressed` sets the state to normal).

### What the daemon does
1. It opens keyboard devices **read-only and never grabs them**. KDE and apps still receive every key, so `Super+Left/Right/Up/Down`, `Super+T`, `Super+Space`, `Super+Return`, `Super+Q`, `Super+1..4` all behave exactly as before. Any Super combo also cancels the "hold" candidate.
2. **Tap** (Super down and up in under `hold_ms`, default 400 ms, nothing else pressed): the daemon does nothing. KDE opens or closes the menu on release, as normal.
3. **Hold** (Super still down alone after `hold_ms`):
   - The daemon taps **F24** on its virtual keyboard. KDE sees "another key", drops the pending menu toggle, and nothing is bound to F24.
   - It starts `pw-record` (mic opens **only now**).
4. **Release** after a hold: recording stops and the clip goes to the selected bot. The menu does not open.
5. If another key is pressed while talking, recording is cancelled and the audio is thrown away.

The tap-vs-hold logic is a small pure state machine (`src/tap_hold.rs`) with unit tests for tap, combo, hold, and cancel.

### Why not the other options

| Approach | Verdict |
|---|---|
| **Read-only evdev + uinput F24 cancel (recommended)** | Doesn't touch KDE's key path. Combos untouched. If the daemon crashes or stops, tap-Super and all combos keep working (fail-safe). Needs `input` group + uinput access. |
| **keyd** (grabs keyboards, re-emits via uinput) | Can do tap/hold (`overload`, `overload_tap_timeout`) and `command()`, but it sits **in front of every keystroke**, is a system service running as root, and `command()` runs as root. A misconfig can break or delay all typing and Super combos, and if keyd dies the keyboard path changes. More risk than needed. |
| **KWin / kglobalaccel shortcuts** | KDE has no "hold modifier" shortcut. Modifier-only shortcuts fire on release and can't tell tap from hold. `kglobalaccel` D-Bus cannot see hold duration. |
| **xdg-desktop-portal GlobalShortcuts** | Gives Activated/Deactivated for normal shortcuts (with modifiers), not a bare Super hold, and would need user binding approval. Not a fit for hold-Super. |
| **Turn off KDE's Meta menu and re-send taps from the daemon** (`[ModifierOnlyShortcuts] Meta=`) | Works, but if the daemon stops, tap-Super stops opening the menu. Worse fail-safe than the F24 approach. |

### Known edge cases (to verify in the VM)
- **Super + mouse click held longer than `hold_ms`**: KDE already cancels the menu on a click, but the daemon only watches keyboards (watching mice would wake it on every mouse move). It could start listening by mistake. Fix later: also watch mouse buttons only, or use a KWin script signal. Rare.
- **F24 cancel timing**: the F24 tap must reach KWin before Super is released. It is sent at `hold_ms`, well before release, but this must be confirmed live.
- Keyboard auto-repeat (value 2) is ignored.

## 3. Resource footprint

Measured on the box (release build, `opt-level = "z"`, LTO, stripped):
- **Idle RSS: about 2.1 MB** (`VmRSS 2152 kB`, of which only ~132 kB is private anonymous memory; the rest is shared library code). Inside the 2–5 MB target.
- Release binary size: ~703 KB. Links only libc, libgcc.
- **Idle CPU: 0%**. The main loop sleeps in `poll()` until a key event arrives. There are no timers while idle, except one timer that runs only while Super is held down.
- **GPU/VRAM: 0**. No graphics APIs are used.
- Mic: closed while idle. `pw-record` runs only between hold-start and release.
- While talking: `pw-record` plus one HTTP request. With the LAN bot, all speech and AI work happens on the laptop.

Not yet measured: idle CPU on a live desktop, and footprint while recording. Those need the VM test.

## 4. Permissions and packaging (needs Matt's yes before installing on his PCs)

- Reading `/dev/input/event*`: user must be in the **`input`** group. Note: this lets the user read all keyboards. The daemon never stores or logs keys; it only checks "Super" vs "anything else".
- Writing `/dev/uinput`: udev rule, e.g. `KERNEL=="uinput", GROUP="input", MODE="0660", OPTIONS+="static_node=uinput"`, and load the `uinput` module.
- Runs as a **systemd user service** in the Plasma session:

```ini
# ~/.config/systemd/user/dankos-copilotd.service
[Unit]
Description=DankOS Copilot (hold Super to talk)
PartOf=graphical-session.target
After=graphical-session.target

[Service]
ExecStart=/usr/bin/dankos-copilotd
Restart=on-failure

[Install]
WantedBy=graphical-session.target
```

- Runtime deps: `pipewire` (`pw-record`), `curl` (only for https cloud bots), `gtk-launch` (already on Plasma systems) and Brave for opening links.
- Later ISO step (separate change, needs approval): copy the binary, udev rule, and user unit into the archiso profile and enable it for new users.

## 5. Voice capture (PipeWire)

- `pw-record --rate 16000 --channels 1 --format s16 <tmp>.wav`: 16 kHz mono, the format Whisper expects.
- Start on hold, stop on release with **SIGINT** so `pw-record` finishes the WAV header. Temp file is deleted after reading.
- Push-to-talk means **no voice activity detection is needed**. The mic is off until Super is held. Optional later: trim silence on the server.
- `max_record_secs` (default 30) caps a stuck recording.

## 6. Backends (same hold-Super feel)

| Backend | Where AI runs | Gaming PC cost | Notes |
|---|---|---|---|
| `lan` (default) | Laptop DankBot over LAN/Tailscale | ~0% GPU/VRAM, tiny CPU for recording | Plain HTTP + bearer token. Use Tailscale for encryption outside the home LAN. |
| `cloud` | Cloud DankBot-protocol endpoint | ~0% GPU | HTTPS via system `curl`. A raw OpenAI/Grok API needs a small bridge that speaks DankBot protocol. |
| `local` | DankBot server on the same PC (`127.0.0.1`) | Uses GPU only while answering | Server unloads models when idle (`keep_alive`); daemon skips listening while busy apps run. |

Local auto-pause (starter): when backend is `local` and `pause_when_busy = true`, the daemon checks `/proc/*/comm` for `gamescope`, `steam`, `blender`, `obs` at hold time. This is a rough check. Later: a KWin script that reports whether the active window is fullscreen, so a fullscreen game is detected exactly and Steam sitting idle in the tray doesn't pause anything.

## 7. Safety tiers (matches Matt's rules)

Every action the bot returns carries a `tier`:
- **safe**: `launch_app`, `open_url` (Brave), `focus_window`, `tile_window`. Runs directly.
- **confirm**: anything that changes the system, installs, deletes, deploys, releases, sends messages, or uses sudo. **Never runs automatically.** Matt must say yes. (Starter only logs "needs your yes"; a confirmation popup is the next step.)
- **anything else**: refused.

Extra guard: app ids must be plain names (`spawn-desktop`), and URLs must start with `http://` or `https://`, so the bot can't sneak shell text through.

## 8. Starter code map (`dankos-copilotd/`)

| File | Job |
|---|---|
| `src/tap_hold.rs` | Pure tap/hold/combo state machine + tests |
| `src/input.rs` | Read-only evdev keyboard listener (non-blocking, `poll`) + uinput F24 menu cancel |
| `src/audio.rs` | `pw-record` start/stop |
| `src/backend.rs` | DankBot HTTP client (plain TCP for http, `curl` for https), base64 + tests |
| `src/actions.rs` | Permission tiers + safe action runner + tests |
| `src/config.rs` | TOML config loader + tests |
| `src/main.rs` | Event loop wiring it together |

Build and test:
```bash
cd /workspace/dankos-polish/copilot/dankos-copilotd
cargo test          # 11 tests pass
cargo build --release
```

Later drop-in location: `tools/copilot/` in the DankOS repo (not done; needs Matt's go-ahead).

## 9. Not done yet / next steps

1. Live VM test in Plasma 6 Wayland: tap opens menu, hold does not open menu, all Super combos still work, measure idle CPU.
2. Confirmation popup for `confirm` actions, and a small "listening…" indicator.
3. KWin script bridge for `focus_window`/`tile_window` and exact fullscreen detection.
4. Spoken replies (TTS) playback.
5. Reference `dankbot-server` for the laptop (see `protocol.md`).
6. Optional: hot-plug keyboards (rescanning `/dev/input`).
