# Desktop launcher export compared with the DankOS repo

Compared `/cursor/stores/bot/dankos-specs/hermes-export/tur54-hermes-export/` with PR #4.

- `dankos-hermes` exists only on the desktop export. It starts `dankos-ollama.service` and runs `~/.local/bin/hermes`. Dank Builder ports this to `/usr/bin/dank-builder-hermes` with `/opt/dankos/hermes`.
- `dankos-hermes.desktop` and `Desktop-DankBot-Hermes.desktop` are identical. Both use `Terminal=true`, icon `freefall`, and `/home/mattdank3eyes/.local/bin/dankos-hermes`. Those absolute home paths are not copied into the repo.
- All five `dankos-dankbot*` desktop scripts add `$HOME/.local/bin` to `PATH`. The repo copies do not.
- Desktop `dankos-dankbot` and `dankos-dankbot-setup` use `~/Applications/Freefall-linux-x86_64.AppImage`. The repo uses `/opt/dankos/freefall`.
- Desktop `dankos-dankbot` adds an interactive terminal loop because Freefall's Linux client exits without a prompt. Dank Builder replaces that loop with the app window.
- Desktop `dankos-dankbot-setup` leaves local `copilot.toml` unchanged so hold-Super keeps talking to the DankBot protocol on port 8765. Dank Builder keeps that rule.
- Invite, route, and autostart differences are the PATH line.

The update replaces DankBot Freefall Vision, Hermes, Mode, Setup, and Pairing Invite with one Dank Builder launcher.
