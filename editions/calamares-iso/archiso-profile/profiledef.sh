#!/usr/bin/env bash
# shellcheck disable=SC2034
# DankOS Edition A (Calamares ISO) — archiso profile definition
# mkarchiso builds the live squashfs + kernel/initramfs (netboot mode), and
# scripts/build-iso.sh packages the hybrid UEFI + BIOS ISO using Limine.
# The installed system also uses Limine + Btrfs + Snapper + limine-snapper-sync.

iso_name="dank-os"
iso_label="DANKOS_01"
iso_publisher="Shard Works Studios <https://github.com/Shard-Works-Studios/DankOS>"
iso_application="DankOS Live/Installer ISO"
iso_version="$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y.%m.%d)"
install_dir="dankos"
buildmodes=('netboot')
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
bootstrap_tarball_compression=('zstd' '-c' '-T0' '--auto-threads=logical' '--long' '-19')
file_permissions=(
  ["/etc/shadow"]="0:0:400"
  ["/etc/gshadow"]="0:0:400"
  ["/etc/sudoers.d/liveuser"]="0:0:440"
  ["/home/liveuser"]="1000:1000:755"
  ["/home/liveuser/.config"]="1000:1000:755"
  ["/home/liveuser/.config/kdeglobals"]="1000:1000:644"
  ["/home/liveuser/.config/kscreenlockerrc"]="1000:1000:644"
  ["/home/liveuser/.config/powerdevilrc"]="1000:1000:644"
  ["/home/liveuser/Desktop"]="1000:1000:755"
  ["/home/liveuser/Desktop/calamares.desktop"]="1000:1000:755"
  ["/root"]="0:0:750"
  ["/usr/lib/os-session-select"]="0:0:755"
  ["/usr/local/bin/dankos-apply-steam-theme"]="0:0:755"
  ["/usr/local/bin/dankos-cleanup-live"]="0:0:755"
  ["/usr/local/bin/dankos-eac-check"]="0:0:755"
  ["/usr/local/bin/dankos-gamemode"]="0:0:755"
  ["/usr/local/bin/dankos-gamemode-session"]="0:0:755"
  ["/usr/local/bin/dankos-gaming-mode"]="0:0:755"
  ["/usr/local/bin/dankos-install-limine"]="0:0:755"
  ["/usr/local/bin/dankos-krohnkite-toggle"]="0:0:755"
  ["/usr/local/bin/dankos-return-to-desktop"]="0:0:755"
  ["/usr/local/bin/dankos-setup-gpu"]="0:0:755"
  ["/usr/local/bin/dankos-setup-hyprland"]="0:0:755"
  ["/usr/local/bin/dankos-update"]="0:0:755"
)
