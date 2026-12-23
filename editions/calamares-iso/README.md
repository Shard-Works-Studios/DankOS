# Edition A — Calamares ISO (Limine + Btrfs Snapshots)

Standalone Arch Linux live ISO built with `archiso` and installed via Calamares.

## Key Components
- **ISO Builder:** `extra/archiso`
- **Installer:** Calamares (AUR `calamares`)
- **Bootloader:** `extra/limine` + AUR `limine-snapper-sync`
- **Filesystem & Rollback:** Btrfs with Snapper (`extra/snapper`, `extra/snap-pac`) automatically adding bootable snapshots to Limine after every `pacman` transaction.
- **GPU Detection:** Source-built `chwd` (GPL-3.0) detects RTX 3060 (NVIDIA open) vs AMD (Steam Deck / Radeon) automatically during live boot and installation.
