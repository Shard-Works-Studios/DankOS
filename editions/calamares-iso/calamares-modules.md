# Calamares Module Sequence Notes (Edition A)

1. `welcome` — Branded from `distro.toml` (zero CachyOS logos/names).
2. `locale` & `keyboard` — User region/layout.
3. `partition` — Default Btrfs layout matching `btrfs-layout.toml` + 1 GiB FAT32 `/boot` (EFI).
4. `users` — User account & sudo setup.
5. `unpackfs` — Copies live squashfs root into `@`.
6. `shellprocess@chwd-gpu` — Runs source-built `chwd -a` to configure NVIDIA (`nvidia-open`) or AMD (`mesa` + `vulkan-radeon`).
7. `shellprocess@limine-snapper` — Installs Limine EFI entry, initializes Snapper config for `/`, enables `limine-snapper-sync`.
8. `finished` — Offers reboot into first-boot `welcome-picker` (Brave default browser, optional tool picker).
