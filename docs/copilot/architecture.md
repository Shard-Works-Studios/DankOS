# DankOS Copilot: hold-Super OS copilot

Tap Super opens and closes the KDE app menu. Hold Super for about 400 ms to talk to DankBot.

## Tap vs hold

`dankos-copilotd` opens keyboard event nodes read-only and never grabs them. Super taps and Super combos stay with KDE. After a hold, the daemon taps F24 on a virtual uinput keyboard so KDE drops the pending menu toggle, records with `pw-record`, and sends the clip when Super is released.

Keyboard access uses a udev rule that tags `ID_INPUT_KEYBOARD` event devices with `uaccess`. The user is not added to the `input` group.

## Local backend

New users get `~/.config/dankos/copilot.toml` with `backend = "local"` and `http://127.0.0.1:8765`.

`dankos-voice` listens on that address, implements DankBot protocol v1, transcribes with Whisper, and asks local Ollama for the reply. Both daemons run as systemd user services in the graphical session. On first start, `dankos-voice` downloads the Whisper model and pulls the Ollama model without blocking login.

Hold-Super shows a listening notification. The transcript and reply are shown with `notify-send`. Failures also notify.

## Permissions

- Keyboard event nodes: udev `uaccess` for `ID_INPUT_KEYBOARD=="1"`
- `/dev/uinput`: udev `uaccess`
- Runtime: PipeWire `pw-record`, `notify-send`

## Code

| Path | Job |
|---|---|
| `tools/dankos-copilotd` | Hold-Super listener and DankBot client |
| `tools/dankos-voice` | Local `/v1/turn` server |
