# Grok Bot always-on user service

Grok Bot starts with the graphical session and restarts if it crashes or quits.

`dankos-grokbot.service` runs `/usr/local/bin/grok-bot`, the ISO launcher for the installed AppImage. `Restart=always` and `RestartSec=5` bring it back. `StartLimitIntervalSec=60` and `StartLimitBurst=5` stop a crash loop from spinning the CPU. `CPUWeight=50` and `MemoryHigh=2G` keep a runaway process from overheating the laptop.

The service is wanted by `graphical-session.target`. Duplicate XDG autostart files named for Grok Bot are removed so the app starts once.

Existing 29.1 machines get the same unit through `dankos-update` and `dankos-immutable-update`. Those updaters run `dankos-grokbot-enable`, which installs the graphical-session wants symlink, enables the user service, and strips leftover autostart entries. No reinstall is required.

## Credits

This follows the always-on user-agent pattern used by other desktops:

- systemd `graphical-session.target` for session-scoped user services: https://www.freedesktop.org/software/systemd/man/latest/systemd.special.html
- Arch Linux user units and `WantedBy=` enablement: https://wiki.archlinux.org/title/Systemd/User
- GNOME Shell X11 unit with `Restart=always`, `StartLimitIntervalSec`, and `StartLimitBurst`: https://gitlab.gnome.org/GNOME/gnome-shell
- KDE Connect user-service examples with `StartLimitIntervalSec`, `StartLimitBurst`, and `RestartSec=5`: https://bgenc.com/running-graphical-user-services-with-systemd/
- KDE Plasma `MemoryHigh` cgroup limits: https://blogs.kde.org/2024/10/18/limit-application-memory-usage-with-systemd/
- systemd `CPUWeight` and `MemoryHigh`: https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html
