#!/usr/bin/env bash
# shellcheck disable=SC2034
# DankOS Edition A (Calamares ISO) — archiso profile definition
# Live ISO boots via standard archiso bootmodes (bios.syslinux + uefi.systemd-boot).
# The installed system uses Limine + Btrfs + Snapper + limine-snapper-sync.

iso_name="dank-os"
iso_label="DANKOS_01"
iso_publisher="Shard Works Studios <https://github.com/Shard-Works-Studios/DankOS>"
iso_application="DankOS Live/Installer ISO"
iso_version="$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y.%m.%d)"
install_dir="dankos"
buildmodes=('iso')
bootmodes=(
  'bios.syslinux'
  'uefi.systemd-boot'
)
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
bootstrap_tarball_compression=('zstd' '-c' '-T0' '--auto-threads=logical' '--long' '-19')
file_permissions=(
  ["/etc/shadow"]="0:0:400"
  ["/root"]="0:0:750"
  ["/usr/local/bin/dankos-install-limine"]="0:0:755"
  ["/usr/local/bin/dankos-setup-gpu"]="0:0:755"
  ["/usr/local/bin/dankos-gaming-mode"]="0:0:755"
)
