# DankOS (`dank-os`)

Custom Arch-based gaming & AAA production Linux OS by **Shard Works Studios**.

## DankBot

DankBot is built into both ISO editions. Hold Super for about 400 ms from anywhere on the desktop to talk. Tap Super opens the launcher. The first login fetches the default Whisper and Ollama models once. After that, `dankos-voice` and Ollama stay off until a turn needs them.


One clean mono-repo feeding all editions of DankOS with shared package manifests, desktop defaults, and custom Rust tooling.

## Single Source of Truth
All OS identity, ISO label, studio branding, and edition defaults live in `distro.toml`.

## Repository Layout
- `distro.toml` — OS identity (`DankOS` / `dank-os`), ISO label (`DANKOS_01`), studio branding, and edition defaults.
- `docs/architecture-spec.md` — Full engineering architecture spec.
- `docs/wayland-gamemode-performance.md` — Wayland defaults, Game Mode, Vulkan, and performance credits.
- `docs/keybinds.md` — Omarchy-style KWin keybinds, tiling toggle, and shortcut cheat sheet.
- `packages/` — Shared declarative package manifests:
  - `base.txt` — Core standalone Arch Linux base
  - `desktop-kde-omarchy.txt` — Minimal KDE Plasma 6 Wayland + Brave + Omarchy-inspired tools
  - `gpu-nvidia.txt` — Native NVIDIA RTX 3060 (Turing+ open kernel modules)
  - `gpu-amd.txt` — Native AMD (Steam Deck / Radeon Mesa + RADV)
  - `gaming-mode.txt` — Gamescope + Steam Gaming Mode + handheld support
  - `optional-tools.toml` — Verified optional tool catalog (Game Dev, 3D/2D Art, Audio/Video/Streaming, Launchers, Local AI, plus reserved slots for **OBST** and **DankPrinter**)
- `editions/calamares-iso/` — **Edition A (Active):** `archiso` profile + Calamares + **Limine** + Btrfs snapshots (`snapper` + `limine-snapper-sync`) + auto GPU detection (`chwd`).
- `editions/immutable/` — **Edition B:** Arkdep + **Limine** + separate pre-built NVIDIA and AMD atomic Btrfs images.
- `editions/cinnamon/` — **Future Edition C:** Placeholder for the separate Arch + Cinnamon-inspired OS build.
- `scripts/` — Shared build & manifest sync scripts (`sync-iso-packages.sh`, `build-iso.sh`).
- `shared/design/` — Shared DankOS design tokens, fonts, Qt theme generation, and iced widgets.
- `tools/dankos-welcome/` — DankOS Welcome app (status, one-click fixes, updater).
- `tools/welcome-picker/` — Optional tool catalog CLI used by the installer.
- `tools/package-installer/` — DankOS Package Installer.
- `tools/dankos-update/` — Rust system updater with one-click full-system updates and one-command rollback (`docs/updater.md`).
- `tools/dank-builder/` — Dank Builder, the standalone Hermes + Freefall + Ollama agent app.
- `docs/dank-builder/credits.md` — Upstream credits for Dank Builder.
- `.github/workflows/` — Automated CI validation (`ci.yml`) and manual ISO builder (`build-calamares-iso.yml`).

## Verify Locally
```bash
cd tools/welcome-picker
cargo test
cargo run -- validate ../../distro.toml ../../packages/optional-tools.toml
```

```bash
cd tools/dankos-update
cargo test --locked
```

```bash
# Check ISO package manifest sync & shell script syntax
./scripts/sync-iso-packages.sh --check
bash -n scripts/*.sh editions/calamares-iso/archiso-profile/profiledef.sh
```

## Legal & Upstream Notes
- Built strictly on standalone Arch Linux (`core`, `extra`, `multilib`).
- Never redistributes CachyOS binary repositories, mirrors, or branding (respects CachyOS Repository & Trademark policies).
- Custom `linux-cachyos` / `linux-cachyos-deckify` kernels and `chwd` are compiled from upstream open-source PKGBUILDs/repos and labeled as unofficial community builds.
