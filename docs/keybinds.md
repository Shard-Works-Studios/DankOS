# DankOS keybinds and tiling

DankOS ships an Omarchy-style keyboard layer on KDE Plasma 6 / KWin 6. Tiling is optional and off by default. Super tap still opens the Plasma application menu. Holding Super for 400 ms is DankOS push-to-talk (`dankos-copilotd`); bare Super is never bound.

## Delivery

KDE bug [456958](https://bugs.kde.org/show_bug.cgi?id=456958) means `/etc/xdg/kglobalshortcutsrc` is not enough. DankOS therefore:

1. Ships the same defaults in `/etc/xdg` and `/etc/skel` for new users.
2. Keeps the canonical bind list in `/usr/share/dankos/keybinds/defaults.toml`.
3. Runs `dankos-keybinds migrate` at login and from `dankos-update` / `dankos-immutable-update`.
4. Records what DankOS applied in `~/.config/dankos/keybinds.toml`. A bind is changed only when it is missing, still a known DankOS/KDE default, or still equal to the stamped value. User edits and a deliberate `none` stay.

The Immutable edition inherits the shared Calamares profile, including these files.

## Tiling

Krohnkite is the maintained KWin 6 tiling script ([anametologin/Krohnkite](https://codeberg.org/anametologin/Krohnkite), version 0.9.11.1, already bundled). Polonium ([zeroxoneafour/polonium](https://github.com/zeroxoneafour/polonium)) is the fallback and is not shipped, so the two engines never run together.

`Super+Shift+T` and the Welcome switch turn the whole layer on or off: Krohnkite plus the directional tile shortcuts. With tiling off, Super+Arrows focus windows through KWin and Super+Shift+Arrows pack them.

## Default binds

| Bind | Action |
| --- | --- |
| Super+Space | Application launcher (KRunner) |
| Super+Return | Konsole |
| Super+Shift+Return or Super+Shift+B | Brave |
| Super+Shift+F | Dolphin |
| Super+Shift+N | Kate |
| Super+Q or Super+W | Close window |
| Super+F | Fullscreen |
| Super+M or Super+Alt+F | Maximize |
| Super+T | Toggle floating (tiling on) |
| Super+Shift+T | Toggle tiling layer |
| Super+Arrows | Focus window / tile |
| Super+Shift+Arrows | Move window / tile |
| Super+Minus / Super+Equal | Resize |
| Super+1..4 | Switch desktop |
| Super+Shift+1..4 | Move window to desktop |
| Super+Tab / Super+Shift+Tab | Next / previous desktop |
| Super+K | Shortcut cheat sheet |
| Super+Ctrl+L | Lock |
| Print | Screenshot |
| Super+Ctrl+C | Spectacle |

The cheat sheet is generated from the live bind file, so it stays current. Open it with Super+K or Welcome → Shortcuts.

## Credits

- Omarchy hotkeys by DHH and contributors: [basecamp/omarchy](https://github.com/basecamp/omarchy), [omacom/omarchy](https://github.com/omacom/omarchy), [Omarchy manual](https://omarchy.org/manual/hotkeys/), [Omarchy 3 hotkeys](https://learn.omacom.io/2/the-omarchy-manual/53/hotkeys)
- Hyprland: [hyprwm/Hyprland](https://github.com/hyprwm/Hyprland)
- KWin: [invent.kde.org/plasma/kwin](https://invent.kde.org/plasma/kwin)
- Krohnkite original: [esjeon/krohnkite](https://github.com/esjeon/krohnkite)
- Krohnkite KWin 6 fork: [anametologin/Krohnkite](https://codeberg.org/anametologin/Krohnkite)
- Polonium: [zeroxoneafour/polonium](https://github.com/zeroxoneafour/polonium)
- KDE shortcut defaults bug: [bugs.kde.org/456958](https://bugs.kde.org/show_bug.cgi?id=456958)
