# DankOS Principles

DankOS is built by **Shard Works Studios** for people who want a fast, clean
Linux gaming and creation system that belongs to them.

## 1. Your computer, your rules

- **No forced online accounts.** You install DankOS and log in with a local account. Nothing asks you to sign up with us.
- **No ID verification.** DankOS never asks who you are.
- **No OS telemetry.** DankOS does not collect or send usage data, crash reports, or hardware profiles.
- **Full user ownership.** You have root, you choose what gets installed, and optional tools are opt-in through the Welcome & Tool Picker.

## 2. Pure engineering focus

- DankOS is judged on speed, stability, and how well it runs games and creative tools.
- No weird politics and no weaponized codes of conduct. We welcome everyone who wants to build, play, and create.
- We borrow good ideas from projects that share this mindset, such as Omarchy's fast, keyboard-first Hyprland setup and Linux Mint / LMDE's no-nonsense defaults.

## 3. Sensible defaults

- **Browser: Brave.** Brave is the default browser, never Firefox.
- **Desktop: KDE Plasma 6** with the Spawn game app charcoal-gray look. An optional Hyprland tiling session is available for people who want it.
- **Bootloader: Limine + Btrfs snapshots.** A snapshot is taken automatically around updates, so a bad update can be rolled back from the Limine boot menu.
- **Fast and light.** Boot does not wait on the network, and compressed zram swap keeps the desktop responsive under heavy load.

## 4. Clean code, no bloat

- Every feature has to earn its place. We ship small, readable configs and scripts instead of big frameworks.
- Changes are verified (builds, tests, CI) before they are called done.
