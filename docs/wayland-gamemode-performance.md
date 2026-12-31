# Wayland, Game Mode, and performance

DankOS ships Plasma Wayland on the Regular and Immutable KDE editions, a dedicated Gamescope Game Mode session, and laptop-safe performance defaults. Existing installs receive the same files through `dankos-update` and `dankos-immutable-update`.

## Wayland

- KDE Regular and Immutable: SDDM greeter uses Wayland. Live autologin uses `Session=plasma`, which is the Plasma 6 Wayland session (`/usr/share/wayland-sessions/plasma.desktop`). The Spawn SDDM theme prefers `plasma.desktop`.
- Cinnamon: Cinnamon 6.8 on Arch ships `cinnamon-wayland`. DankOS now starts that session from LightDM for live and installed users. The X11 `cinnamon` session stays available as a fallback. LightDM and Slick Greeter can still draw the login screen on X11.
- Game Mode and Hyprland remain Wayland compositors. XWayland stays available for older games.

## Vulkan

The ISO package lists already include:

- NVIDIA: `nvidia-utils`, `lib32-nvidia-utils`
- AMD: `vulkan-radeon`, `lib32-vulkan-radeon`
- Intel: `vulkan-intel`, `lib32-vulkan-intel`
- Loaders and tools: `vulkan-icd-loader`, `lib32-vulkan-icd-loader`, `vulkan-tools`

`dankos-setup-gpu` installs the matching ICD set after PCI detection. `scripts/check-wayland-vulkan.sh` verifies the manifests.

## Game Mode

The Plasma taskbar button and Cinnamon favorite start a dedicated Gamescope session, not nested Gamescope inside the desktop. Steam Big Picture is the client. Steam's Switch to Desktop calls `steamos-session-select`, which runs `/usr/lib/os-session-select` and returns to Plasma Wayland or Cinnamon Wayland. Fallback: `dankos-gamemode return` or the Return to Desktop launcher.

NVIDIA uses `nvidia-open` with `nvidia_drm.modeset=1`. Hybrid laptops do not force `__GLX_VENDOR_LIBRARY_NAME=nvidia` for the whole session.

The session tool is `tools/dankos-gamemode` (Rust). The old launcher names remain as wrappers.

## Performance

Defaults live in vendor paths so Immutable image updates can replace them:

- sysctl: swappiness 100, page-cluster 0, vfs_cache_pressure 50, dirty ratios, max_map_count, file-max, netdev backlog
- zram: zstd, half of RAM capped at 8 GiB, swap priority 100
- THP defrag: `defer+madvise`
- I/O schedulers: bfq on HDDs, mq-deadline on SATA SSDs, none on NVMe
- `ntsync` module load
- `/etc/gamemode.ini` and `/etc/xdg/MangoHud.conf`
- `scx-scheds` is installed; `scx_lavd` starts only while Game Mode is running

Welcome has a toggle for these defaults. `ananicy-cpp` is not enabled because it fights Feral GameMode over process niceness.

The ISO still uses the stock Arch `linux` kernel. The unofficial `linux-cachyos` builds stay in the separate kernel workflow. x86-64-v3 rebuilds of Arch packages are not shipped here.

## Credits

- CachyOS settings: https://github.com/CachyOS/CachyOS-Settings
- CachyOS ananicy rules: https://github.com/CachyOS/ananicy-rules
- sched-ext: https://github.com/sched-ext/scx
- ChimeraOS gamescope-session: https://github.com/ChimeraOS/gamescope-session
- Open Gaming Collective gamescope-session-steam: https://github.com/OpenGamingCollective/gamescope-session-steam
- Bazzite: https://github.com/ublue-os/bazzite
- Jovian-NixOS: https://github.com/Jovian-Experiments/Jovian-NixOS
- Valve Gamescope: https://github.com/ValveSoftware/gamescope
- Feral GameMode: https://github.com/FeralInteractive/gamemode
- MangoHud: https://github.com/flightlessmango/MangoHud
- Linux Mint Cinnamon: https://github.com/linuxmint/cinnamon
