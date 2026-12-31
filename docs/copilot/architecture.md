# DankBot: hold-Super OS copilot

DankBot is a first-class part of both DankOS ISO editions. Tap Super opens and closes the KDE app menu. Hold Super for 4 seconds to talk to DankBot from anywhere on the desktop.

## Tap vs hold

`dankos-copilotd` opens keyboard event nodes read-only and never grabs them. Super taps and Super combos stay with KDE. After Super has been held for about 1 second, DankBot shows `keep holding…`. At 4 seconds it cancels the pending menu with F24, shows `DankBot – Listening…`, records with `pw-record`, and sends the clip when Super is released.

The hold threshold is `hold_ms` in `copilot.toml`. The shipped default is `4000`.

The listener sleeps in `poll()` until a key event arrives. There is no idle timer and no polling loop.

Keyboard access uses a udev rule that tags `ID_INPUT_KEYBOARD` event devices with `uaccess`. The user is not added to the `input` group.

## Local backend

New users get `~/.config/dankos/copilot.toml` with `backend = "local"`, `hold_ms = 4000`, and `http://127.0.0.1:8765`. No extra DankBot setup is required.

`dankos-voice.socket` listens on `127.0.0.1:8765`. systemd starts `dankos-voice` only when a request arrives. The server exits after 15 seconds idle. `dankos-ollama` starts only for a turn, unloads the model with `keep_alive = 0`, and is stopped when the voice server exits.

Whisper is given an initial prompt built from `whisper_vocabulary` in `voice.toml`. The default names are DankOS, Dank Builder, DankBot, Shardscape, Shardfall, Shard Works Studios, and Matt.

Model downloads run once: a graphical-session oneshot fetches them on first boot, and a turn fetches anything still missing. After that, `~/.local/share/dankos/voice/models.ready` and the on-disk model files skip the download.

The transcript and reply are shown with `notify-send`. Failures also notify.

## Idle cost

Measured on the DankOS Immutable live ISO in QEMU, with a virtio keyboard, after `dankos-copilotd` had been sitting in `poll()`:

- Idle RSS: 2644 kB
- Idle CPU: 0 clock ticks over 20 seconds (`CLK_TCK=100`), which is 0.0% CPU

`dankos-voice` was inactive while idle. The voice socket stayed active. First-boot model fetch starts Ollama once, then the voice server stops it after idle.

## Permissions

- Keyboard event nodes: udev `uaccess` for `ID_INPUT_KEYBOARD=="1"`
- `/dev/uinput`: udev `uaccess`
- Runtime: PipeWire `pw-record`, `notify-send`

## Code

| Path | Job |
|---|---|
| `tools/dankos-copilotd` | Hold-Super listener and DankBot client |
| `tools/dankos-voice` | Socket-activated local `/v1/turn` server |
