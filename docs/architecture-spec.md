# Custom Arch-Based Gaming & Production OS — Engineering Architecture Spec

DankBot is built into both ISO editions. Hold Super for about 400 ms to talk. Tap Super opens the launcher. Default models are fetched once on first boot, and the voice stack stays idle until a turn needs it.

**OS Name:** `DankOS` (`dank-os`, single-file configurable via `repo/distro.toml`)  
**Studio:** Shard Works Studios  
**Target Hardware:** NVIDIA Desktop (RTX 3060 / Turing+ open kernel modules) & AMD Handheld/Desktop (Steam Deck / Radeon)  
**Verified:** December 23, 2026 (America/Chicago)

---

## 1. Shared Mono-Repo Architecture

One clean mono-repo (`/workspace/custom-gaming-os/repo/`) acts as the single source of truth for branding, package manifests, desktop configuration, and custom Rust system tools. Renaming the OS once Matt picks the final name requires editing only `distro.toml` (and regenerating templated configs).

```text
repo/
├── distro.toml                  # Single source of truth: name, codename, version, branding
├── packages/
│   ├── base.txt                 # Core Arch base, Btrfs, PipeWire, NetworkManager, Flatpak
│   ├── desktop-kde-omarchy.txt  # Minimal KDE Plasma 6 Wayland + Brave + Omarchy-inspired tools
│   ├── gpu-nvidia.txt           # RTX 3060 / Turing+ open NVIDIA stack
│   ├── gpu-amd.txt              # Steam Deck / Radeon Mesa + RADV Vulkan stack
│   ├── gaming-mode.txt          # Gamescope, Steam, GameMode, MangoHud, handheld helpers
│   └── optional-tools.toml      # Declarative picker manifest (Game Dev, 3D/2D, AV, Launchers, AI)
├── editions/
│   ├── calamares-iso/           # Edition A: archiso + Calamares + Limine + Btrfs snapshots
│   ├── immutable/               # Edition B: Arkdep + Limine (post-deploy hook) + pre-built NVIDIA & AMD images
│   └── cinnamon/                # Future Edition C: Separate Arch + Cinnamon-inspired build (stub)
└── tools/
    └── welcome-picker/          # Custom Rust welcome & optional tool picker (core + CLI + future iced UI)
```

### Edition Comparison

| Dimension | Edition A: Calamares ISO | Edition B: Immutable | Future Edition C: Cinnamon |
| :--- | :--- | :--- | :--- |
| **Base** | Standalone Arch Linux | Standalone Arch Linux | Standalone Arch Linux |
| **Bootloader** | Limine + `limine-snapper-sync` | Limine (via Arkdep post-deploy hook) | TBD (separate build) |
| **Rollback** | Btrfs + Snapper + `snap-pac` | Atomic read-only Btrfs subvolumes (Arkdep) | Separate build |
| **GPU Strategy** | Live detection via source-built `chwd` | Separate pre-built `-nvidia` and `-amd` images | Separate build |
| **Desktop** | KDE Plasma 6 Wayland + Omarchy-inspired | KDE Plasma 6 Wayland + Omarchy-inspired | Cinnamon-inspired (separate) |

---

## 2. Immutable Edition Builder Comparison (2026 State)

| Tool | Repo | Mechanism | Bootloader | Assessment |
| :--- | :--- | :--- | :--- | :--- |
| **Arkdep** *(Recommended)* | `arkanelinux/arkdep` | Read-only Btrfs subvolume deployments + `dracut` | `systemd-boot` (native) | Built specifically for Arch Linux, minimal/hackable, natively supports `systemd-boot` and multiple named image variants (`-nvidia`, `-amd`). Active development — pin release tags/commits in CI. |
| **ChimeraOS `frzr`** | `ChimeraOS/frzr` | Read-only Btrfs subvolumes + overlayfs `/etc` | `systemd-boot` | Proven on gaming handhelds, but tightly coupled to ChimeraOS appliance assumptions; less clean for a hybrid desktop + production workstation OS. |
| **`bootc-arch`** | `sleepyoh/bootc-arch` | OCI container image via `bootc` (based on `bootcrew/mono`) | `systemd-boot` / UKI | Promising long-term direction (LUKS2 + signed OCI images), but explicitly marked experimental / personal repo with no support. Revisit once upstream Arch `bootc` stabilizes. |

**Decision:** Standardize Edition B on **Arkdep** with two clean image streams (`dank-os-nvidia` and `dank-os-amd`) fed from the exact same `packages/` manifests as Edition A.

---

## 3. Kernel, Gaming Mode & Legal Compliance

### CachyOS Policy Compliance (Verified Dec 23, 2026)
- **Repository Usage Policy (`wiki.cachyos.org/policy/repository_policy/`, Sec. 6–7):** Redistributing CachyOS repositories, mirrors, or binary packages from CachyOS repos — or shipping tools/docs that guide users to enable CachyOS repos — is **strictly prohibited** in third-party distros.
- **Trademark Policy (`wiki.cachyos.org/policy/trademark_policy/`, Sec. 3.1 & 4.1):**
  - **Permitted:** Building `linux-cachyos`, `linux-cachyos-deckify`, and `chwd` **from upstream CachyOS source** (`CachyOS/linux-cachyos`, `CachyOS/chwd`), keeping upstream package names if clearly labeled as **unofficial, community-maintained builds** not provided or supported by CachyOS.
  - **Prohibited:** Any CachyOS name, logo, or artwork in our OS name, `os-release`, boot screen, installer, or desktop theme.

### Kernel Targets
- **Desktop / NVIDIA RTX 3060:** Source-built `linux-cachyos` (BORE scheduler) + kernel-matched `nvidia-open` module (or `nvidia-open-dkms` fallback).
- **Steam Deck / AMD Handheld:** Source-built `linux-cachyos-deckify` (handheld/Deck patches).

### SteamOS-Style Gaming Mode Stack
- **Compositor:** `extra/gamescope` (3.17.3, BSD-2-Clause)
- **Session:** `OpenGamingCollective/gamescope-session-steam` (AUR `gamescope-session-steam-git`)
- **Client:** `multilib/steam` (1.0.0.87, proprietary — pulled from Arch multilib, never redistributed as a modified Valve image)
- **Performance & Overlay:** `extra/gamemode` (1.8.2), `extra/mangohud` (0.8.4)
- **Steam Deck / Handheld Hardware:** AUR `jupiter-hw-support`, `steamdeck-dsp`, and `inputplumber-bin` (v0.86.1) or `hhd` (v4.1.12)
- **NVIDIA Gaming Mode Caveat:** RTX 3060 works smoothly on KDE Plasma 6 Wayland with `nvidia-open` (620.x). Inside nested `gamescope` Gaming Mode on NVIDIA, minor Steam UI quirks can occur (mitigation: disable Steam's "GPU accelerated rendering in web views" if menus flicker).

---

## 4. Native NVIDIA (RTX 3060) & AMD (Steam Deck) GPU Support

- **Hardware Detection Tool:** Source-built `CachyOS/chwd` (Rust, **GPL-3.0-only**, v1.25.0) using our own clean `profiles.toml` (omitting CachyOS-repo-only helpers unless built from source).
- **NVIDIA Profile (RTX 3060 / Turing+):** `nvidia-open-dkms` (or kernel-matched `-nvidia-open`), `nvidia-utils`, `lib32-nvidia-utils`, `egl-wayland`, `libva-nvidia-driver`, `vulkan-icd-loader`, `lib32-vulkan-icd-loader`.
- **AMD Profile (Steam Deck / Radeon):** `mesa`, `lib32-mesa`, `vulkan-radeon`, `lib32-vulkan-radeon`, `vulkan-icd-loader`, `lib32-vulkan-icd-loader`, `linux-firmware-amdgpu`.
- **Edition A (Calamares ISO):** Runs `chwd` live detection during boot/install and configures the matched driver stack automatically.
- **Edition B (Immutable / Arkdep):** Ships two separate pre-built images (`-nvidia` and `-amd`) so GPU drivers are baked cleanly into the read-only root without client-side DKMS builds.

---

## 5. Desktop Experience: KDE Plasma 6 Wayland + Omarchy-Inspired

- **Minimal KDE Base:** `plasma-desktop` (6.8.4), `kwin` (6.8.4), `sddm` (0.21.0), `pipewire`, `pipewire-pulse`, `wireplumber`, `networkmanager`, `konsole`, `dolphin`, `kate`, `flatpak` — avoiding full `plasma-meta` / `kde-applications` bloat.
- **Browser:** **Brave** (AUR `brave-bin`) — never Firefox or Chromium.
- **Omarchy-Inspired Atmosphere on KWin 6 Wayland:**
  - **Dynamic Tiling (Optional/Toggleable):** **Krohnkite** KWin 6 script (pure JS, zero recompile).
  - **Keyboard-First Shortcuts:** Omarchy-style bindings on KWin 6, documented in `docs/keybinds.md`. Defaults live in `/usr/share/dankos/keybinds/defaults.toml`, ship through `/etc/xdg` and `/etc/skel`, and reach existing users through `dankos-keybinds migrate` in the updater. Super tap still opens the app menu; hold-Super remains 400 ms push-to-talk.
  - **Declarative Theme Switcher:** Palette definitions under `/usr/share/<codename>/themes/` switching Plasma colors, Konsole, and terminal themes in one action (inspired by Omarchy's `docs/theming.md` and `Wizmo-inc/plasmarchy`).

---

## 6. Build Pipeline Recommendation

Current box constraints: Debian Linux, 8 cores, 15 GB RAM, ~61 GB free on `/workspace`, **no KVM** (cannot run hardware-accelerated VM tests locally).

1. **Primary Build CI (Recommended):** **GitHub Actions** (`ubuntu-latest` public runners + `archlinux:latest` container) with an initial runner disk-cleanup step (~45+ GB free, 6-hour timeout) to:
   - Compile `linux-cachyos`, `linux-cachyos-deckify`, `chwd`, and `welcome-picker` from source.
   - Build Edition A ISO via `archiso` and Edition B images via Arkdep.
   - Upload artifacts / GitHub Releases (only after explicit approval from Matt).
2. **Local / VM Testing:** Because this box lacks KVM, final bootable VM verification (QEMU/KVM + OVMF UEFI) should run on an Arch/KVM host or Matt's test VM when approved — never directly on Matt's main PCs without his explicit go-ahead.

---

## 7. Verified Optional Tool Sources

All entries live declaratively in `repo/packages/optional-tools.toml`:

- **Game Dev:** Godot (`extra/godot` 4.8), TrenchBroom (AUR `trenchbroom-bin` 2025.3), **Talos Engine** (*caveat:* `https://talosengine.ai` is currently in free beta/waitlist with no Arch/AUR/Flatpak package yet — external waitlist slot), **Spawn Desktop** (official Linux AppImage `https://spawnfile.io/desktop/releases/Spawn-latest.AppImage`, installed per-user to `~/.local/bin/Spawn.AppImage` with a `spawn-desktop.desktop` menu entry; download page `https://www.spawn.co/download`).
- **3D / 2D Art:** Blender (`extra/blender`), Blockbench (AUR `blockbench-bin` 5.2.4 / Flatpak `net.blockbench.Blockbench`), Material Maker (AUR `material-maker-bin` 1.8), Krita (`extra/krita` 6.0.5), GIMP (`extra/gimp` 3.2.8), Inkscape (`extra/inkscape` 1.4.4).
- **Audio / Video / Streaming:** Ardour (`extra/ardour` 9.11), LMMS (`extra/lmms` 1.2.2), Audacity (`extra/audacity` 3.7.9), Kdenlive (`extra/kdenlive` 26.12.0), Shotcut (`extra/shotcut` 26.11.15), OBS Studio (`extra/obs-studio` 33.0.3), plus planned placeholder slot for **OBST** (Off-Brand Studio).
- **Gaming Launchers:** Steam (`multilib/steam` 1.0.0.87 — default auto-install), Heroic Games Launcher (AUR `heroic-games-launcher-bin` 2.22.4 / Flatpak `com.heroicgameslauncher.hgl`), Lutris (`extra/lutris` 0.5.23), Bottles (Flatpak `com.usebottles.bottles` — recommended upstream; AUR `bottles` also exists), RetroArch (`extra/retroarch` 1.22.2), ProtonPlus (AUR `protonplus` 0.6.10 / Flatpak `com.vysp3r.ProtonPlus`).
- **Local AI (Optional Checkboxes Only):** Ollama (`extra/ollama` 0.40.25 + `ollama-cuda` for RTX 3060 / `ollama-rocm` or `ollama-vulkan` for AMD), ComfyUI (AUR `comfyui` 0.48.0 / `comfy-desktop-bin` 1.3.0), Krita AI Diffusion (AUR `krita-ai-diffusion` 2.0.1), plus planned placeholder slot for **DankPrinter** (Matt's custom text-to-2D-to-3D model tool).

---

## 8. Custom Rust System Tools — GUI Framework Pick

| Framework | Wayland / KDE Fit | Footprint | Verdict |
| :--- | :--- | :--- | :--- |
| **`iced`** *(Recommended)* | Native Wayland (`winit` + `wgpu`/tiny-skia); no GTK bloat on KDE | ~8.5 MiB stripped | Clean Elm-like MVU architecture, great custom theming (matches Omarchy aesthetic), proven in System76 COSMIC on Linux Wayland. |
| `egui` / `eframe` | Native Wayland | ~10.5 MiB stripped | Best for developer/debug overlays, but immediate-mode layouts and styling fight against polished consumer welcome UIs. |
| `gtk4-rs` | Native Wayland, but pulls GTK4/libadwaita onto KDE | Heavier runtime deps | Feels foreign on KDE Plasma 6 and adds unnecessary runtime dependencies. |

**Architecture:** Split `tools/welcome-picker` into a clean, zero-UI-dependency core + CLI validator now (fast headless `cargo test`), with an `iced` desktop frontend crate layering directly on top of the validated core.

<!-- End of architecture spec -->
