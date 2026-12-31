# Build 2 — DankOS Cinnamon Edition (Arch + Cinnamon, Limine + Btrfs)

Rock-solid, familiar, no-nonsense desktop inspired by Linux Mint / LMDE, built on the
**same shared DankOS core** as Edition A (KDE Plasma). Nothing from the shared base is
copied into this folder.

## How it is assembled (zero duplication)
`scripts/build-cinnamon-profile.sh` generates `out/cinnamon-profile/` at build time:

1. Copy the shared base `editions/calamares-iso/archiso-profile/`.
2. Remove the KDE-only paths listed in `kde-only-paths.txt` (Plasma/KWin/Konsole/SDDM/Krohnkite config).
3. Copy `overlay/` (the Cinnamon-only delta) on top.
4. Point `display-manager.service` at LightDM.
5. Create 9 wallpaper symlinks from `background-links.txt` so the shared 4K wallpapers show in Cinnamon Backgrounds.
6. Copy `/etc/skel/.config` into `/home/liveuser` (live user gets the same defaults).
7. Generate `packages.x86_64` from `packages/base.txt` + `packages/desktop-cinnamon.txt` + `packages/gaming-mode.txt` + `editions/calamares-iso/packages-live.txt`.
8. Adjust the generated `profiledef.sh` (edition label, drop permission entries for removed KDE files).

`--check` verifies the result (KDE paths gone, shared core present and byte-identical to the base,
9 wallpapers, LightDM, required packages present, no other browser / Plasma / SDDM / Konsole packages).

Because the profile is generated, fixes to Calamares, Limine, Btrfs, `dankos-update`, the logo,
and the 9 wallpapers in the shared base reach the Cinnamon edition automatically on the next build.

## Shared core reused unchanged
- `distro.toml` identity (DankOS, Shard Works Studios, Brave default browser, Limine)
- Calamares installer + Spawn-styled branding (`etc/calamares/`)
- Limine live boot menu + `dankos-install-limine` (Limine + Snapper on the installed system)
- Btrfs subvolume layout, `dankos-cleanup-live`, `dankos-setup-gpu`, `dankos-eac-check`
- `dankos-update` + its user timer (5 min after login, every 4 hours)
- DankOS 3D crystal logo, all 9 4K wallpapers
- `dankos-welcome` (Welcome & Tool Picker) and `dankos-copilotd` via the shared local `[dankos]` repo, same as Edition A

## Cinnamon delta (`overlay/`)
| Path | Purpose |
|---|---|
| `etc/group`, `etc/gshadow` | Adds the `autologin` group with `liveuser` (LightDM requires it for auto-login) |
| `etc/lightdm/lightdm.conf.d/50-dankos-live.conf` | Live ISO auto-login into Cinnamon Wayland (removed on install by patched `dankos-cleanup-live`) |
| `etc/lightdm/lightdm.conf.d/60-dankos-greeter.conf` | Slick Greeter + Cinnamon Wayland session for installed users; X11 `cinnamon` stays selectable |
| `etc/lightdm/slick-greeter.conf` | Login screen: Cyber Shrine 4K wallpaper, `#070708` background, DankOS logo, Adwaita-dark |
| `usr/share/glib-2.0/schemas/99_dankos_cinnamon.gschema.override` | Dark theme, Papirus-Dark icons, Cyber Shrine wallpaper, DankOSSpawn shell theme, bottom panel, `dankos-logo` menu icon, Brave/Nemo/Terminal favorites, gnome-terminal default, Mint-style desktop icons |
| `etc/skel/.config/gtk-3.0/gtk.css`, `etc/skel/.config/gtk-4.0/gtk.css` | Spawn cyan `#3CC8D2` accent override |
| `etc/skel/.config/mimeapps.list` | Brave as default browser, Nemo for folders, xed for text |
| `usr/share/themes/DankOSSpawn/` | Cinnamon shell theme: imports Cinnamon's default theme, then charcoal panel `#131314`, obsidian `#070708`, cyan accents |
| `usr/share/gnome-background-properties/dankos.xml` | Lists the 9 DankOS wallpapers in Cinnamon Backgrounds |
| `usr/local/bin/dankos-cinnamon-live-defaults` + `etc/xdg/autostart/...` | Turns off screen lock/blanking for `liveuser` only |
| `usr/share/applications/dankos-update.desktop` | Same launcher, opens in `xdg-terminal-exec` (gnome-terminal) instead of Konsole |
| `etc/xdg/xdg-terminals.list` | Makes gnome-terminal the terminal used by `xdg-terminal-exec` (the "Update Now" notification action falls back to it when Konsole is absent) |

## Required shared-core change
`shared-core-changes.patch` (in the staging folder) makes two tiny shared edits:
- `dankos-cleanup-live`: also removes the LightDM live auto-login file (no-op on KDE).
- `scripts/build-iso.sh`: optional `PROFILE_DIR` override so the same Limine ISO packager builds both editions.

## Build
```bash
./scripts/build-cinnamon-profile.sh --check   # assemble + verify only
./scripts/build-cinnamon-iso.sh              # assemble, verify, build the Limine ISO
```
CI: `.github/workflows/build-cinnamon-iso.yml` (manual `workflow_dispatch` only). No public release.

## Not yet verified
No ISO has been built or booted from this staged profile yet. Needs a real ISO build + VM boot to confirm
LightDM auto-login, the gschema defaults, the menu logo, the theme import, and the Calamares install path.
