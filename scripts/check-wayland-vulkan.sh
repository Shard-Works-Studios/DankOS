#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fail=0
check() {
  local desc="$1"
  shift
  if "$@"; then
    echo "OK: ${desc}"
  else
    echo "FAIL: ${desc}" >&2
    fail=1
  fi
}

PKGS="${ROOT}/editions/calamares-iso/archiso-profile/packages.x86_64"
for p in vulkan-tools vulkan-icd-loader lib32-vulkan-icd-loader vulkan-radeon lib32-vulkan-radeon vulkan-intel lib32-vulkan-intel nvidia-utils lib32-nvidia-utils; do
  check "ISO package ${p}" grep -qx "${p}" "${PKGS}"
done
check "SDDM greeter is Wayland" grep -qx 'DisplayServer=wayland' "${ROOT}/editions/calamares-iso/archiso-profile/airootfs/etc/sddm.conf.d/10-dankos-theme.conf"
check "live autologin session is plasma" grep -qx 'Session=plasma' "${ROOT}/editions/calamares-iso/archiso-profile/airootfs/etc/sddm.conf.d/autologin.conf"
check "SDDM theme prefers plasma.desktop" grep -q 'plasma.desktop' "${ROOT}/editions/calamares-iso/archiso-profile/airootfs/usr/share/sddm/themes/dankos-spawn/Main.qml"
check "NVIDIA modeset is enabled" grep -q 'modeset=1' "${ROOT}/editions/calamares-iso/archiso-profile/airootfs/etc/modprobe.d/dankos-nvidia.conf"
check "Game Mode session file exists" test -f "${ROOT}/editions/calamares-iso/archiso-profile/airootfs/usr/share/wayland-sessions/dankos-gamemode.desktop"
check "performance sysctl file exists" test -f "${ROOT}/editions/calamares-iso/archiso-profile/airootfs/usr/lib/sysctl.d/90-dankos-performance.conf"
check "Cinnamon live session is Wayland" grep -qx 'autologin-session=cinnamon-wayland' "${ROOT}/editions/cinnamon-iso/overlay/airootfs/etc/lightdm/lightdm.conf.d/50-dankos-live.conf"

if [[ "${fail}" -ne 0 ]]; then
  echo "Wayland/Vulkan checks failed" >&2
  exit 1
fi
echo "OK: Wayland and Vulkan defaults verified."
