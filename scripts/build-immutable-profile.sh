#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE_PROFILE="${REPO_ROOT}/editions/calamares-iso/archiso-profile"
EDITION_DIR="${REPO_ROOT}/editions/immutable"
OVERLAY_DIR="${EDITION_DIR}/overlay"
OUT_PROFILE="${OUT_PROFILE:-${REPO_ROOT}/out/immutable-profile}"
CHECK=0
[[ "${1:-}" == "--check" ]] && CHECK=1

MANIFESTS=(
  "${REPO_ROOT}/packages/base.txt"
  "${REPO_ROOT}/packages/desktop-kde-omarchy.txt"
  "${REPO_ROOT}/packages/gaming-mode.txt"
  "${REPO_ROOT}/packages/gaming-next.txt"
  "${REPO_ROOT}/packages/performance.txt"
  "${REPO_ROOT}/packages/vm-overlay.txt"
  "${REPO_ROOT}/packages/dankbot.txt"
  "${REPO_ROOT}/editions/calamares-iso/packages-live.txt"
)

die() { echo "error: $*" >&2; exit 1; }

for required in "${BASE_PROFILE}" "${OVERLAY_DIR}" "${EDITION_DIR}/arkdep-build.toml" "${EDITION_DIR}/targets/amd.env" "${EDITION_DIR}/targets/nvidia.env" "${MANIFESTS[@]}"; do
  [[ -e "${required}" ]] || die "missing ${required}"
done

case "${OUT_PROFILE}" in
  "${REPO_ROOT}"|"${BASE_PROFILE}"*|"/"|"") die "refusing to write OUT_PROFILE=${OUT_PROFILE}" ;;
esac

rm -rf "${OUT_PROFILE}"
mkdir -p "${OUT_PROFILE}"
cp -a "${BASE_PROFILE}/." "${OUT_PROFILE}/"

cp -a "${OVERLAY_DIR}/." "${OUT_PROFILE}/"

install -d -m 0755 "${OUT_PROFILE}/airootfs/etc/arkdep/targets"
install -m 0644 "${EDITION_DIR}/arkdep-build.toml" "${OUT_PROFILE}/airootfs/etc/arkdep/arkdep-build.toml"
install -m 0644 "${EDITION_DIR}/targets/amd.env" "${OUT_PROFILE}/airootfs/etc/arkdep/targets/amd.env"
install -m 0644 "${EDITION_DIR}/targets/nvidia.env" "${OUT_PROFILE}/airootfs/etc/arkdep/targets/nvidia.env"

install -d -m 0755 "${OUT_PROFILE}/airootfs/etc/systemd/user/timers.target.wants"
rm -f "${OUT_PROFILE}/airootfs/etc/systemd/user/timers.target.wants/dankos-update-check.timer"
ln -sfn ../dankos-immutable-update-check.timer "${OUT_PROFILE}/airootfs/etc/systemd/user/timers.target.wants/dankos-immutable-update-check.timer"

rm -f "${OUT_PROFILE}/airootfs/usr/share/applications/dankos-update.desktop"
rm -f "${OUT_PROFILE}/airootfs/usr/share/applications/dankos-update-rollback.desktop"

chmod 0755 "${OUT_PROFILE}/airootfs/usr/local/bin/dankos-immutable-update" "${OUT_PROFILE}/airootfs/usr/local/bin/dankos-arkdep-limine-sync" "${OUT_PROFILE}/airootfs/usr/local/bin/dankos-install-immutable" "${OUT_PROFILE}/airootfs/usr/local/bin/dankos-immutable-initrd"

cat "${MANIFESTS[@]}" | sed 's/#.*//' | tr -d '\r' | awk 'NF { print $1 }' | LC_ALL=C sort -u > "${OUT_PROFILE}/packages.x86_64"

PROFILEDEF="${OUT_PROFILE}/profiledef.sh"
TMP_DEF="$(mktemp)"
trap 'rm -f "${TMP_DEF}"' EXIT
awk '
  /^iso_name=/ { print "iso_name=\"dank-os-immutable\""; next }
  /^iso_label=/ { print "iso_label=\"DANKOS_IMM\""; next }
  /^iso_application=/ { print "iso_application=\"DankOS Immutable Live/Installer ISO\""; next }
  /^\)/ && !added {
    print "  [\"/usr/local/bin/dankos-arkdep-limine-sync\"]=\"0:0:755\""
    print "  [\"/usr/local/bin/dankos-immutable-update\"]=\"0:0:755\""
    print "  [\"/usr/local/bin/dankos-install-immutable\"]=\"0:0:755\""
    print "  [\"/usr/local/bin/dankos-immutable-initrd\"]=\"0:0:755\""
    added = 1
  }
  { print }
' "${PROFILEDEF}" > "${TMP_DEF}"
mv "${TMP_DEF}" "${PROFILEDEF}"
trap - EXIT

echo "Assembled Immutable profile at ${OUT_PROFILE} ($(grep -vc '^#' "${OUT_PROFILE}/packages.x86_64") packages)."

[[ "${CHECK}" -eq 1 ]] || exit 0

fail=0
check() {
  local desc="$1"; shift
  if "$@"; then echo "OK: ${desc}"; else echo "FAIL: ${desc}" >&2; fail=1; fi
}

has_file() { [[ -f "${OUT_PROFILE}/$1" ]]; }
has_exec() { [[ -x "${OUT_PROFILE}/$1" ]]; }
no_path() { [[ ! -e "${OUT_PROFILE}/$1" && ! -L "${OUT_PROFILE}/$1" ]]; }
pkg_present() { grep -qx "$1" "${OUT_PROFILE}/packages.x86_64"; }
pkg_absent() { ! grep -qx "$1" "${OUT_PROFILE}/packages.x86_64"; }

check "profiledef.sh parses" bash -n "${PROFILEDEF}"
check "iso_name is dank-os-immutable" grep -qx 'iso_name="dank-os-immutable"' "${PROFILEDEF}"
check "iso_label is DANKOS_IMM" grep -qx 'iso_label="DANKOS_IMM"' "${PROFILEDEF}"

for shared in airootfs/etc/calamares/modules/partition.conf airootfs/etc/calamares/modules/mount.conf airootfs/usr/local/bin/dankos-install-limine airootfs/usr/local/bin/dankos-cleanup-live airootfs/usr/local/bin/dankos-setup-gpu airootfs/usr/local/bin/dankos-setup-handheld airootfs/usr/local/bin/dankos-imac-setup airootfs/usr/local/bin/dankos-gamemode-session airootfs/usr/local/bin/dankos-setup-hyprland airootfs/usr/local/bin/dankos-dankbot airootfs/usr/local/bin/dankos-dankbot-autostart airootfs/usr/local/bin/dankos-dankbot-invite airootfs/usr/local/bin/dankos-dankbot-route airootfs/usr/local/bin/dankos-dankbot-setup airootfs/usr/local/bin/dankos-pkg-helper airootfs/usr/share/polkit-1/actions/org.dankos.pkghelper.policy airootfs/usr/share/applications/dankos-appimage-handler.desktop airootfs/etc/skel/.config/mimeapps.list airootfs/usr/lib/systemd/user/dankos-ollama.service airootfs/etc/udev/rules.d/71-dankos-game-devices.rules airootfs/etc/udev/rules.d/70-dankos-copilot.rules airootfs/usr/lib/systemd/user/dankos-voice.service airootfs/usr/lib/systemd/user/dankos-voice.socket airootfs/usr/lib/systemd/user/dankos-voice-fetch.service airootfs/usr/lib/systemd/user/dankos-copilotd.service airootfs/usr/lib/systemd/user/dankos-grokbot.service airootfs/usr/local/bin/dankos-grokbot-enable airootfs/usr/local/bin/dankos-pacman-keyring airootfs/etc/xdg/kwalletrc airootfs/etc/skel/.config/dankos/copilot.toml airootfs/etc/systemd/system/dankos-handheld-setup.service airootfs/usr/share/pixmaps/dankos-logo.png airootfs/usr/share/icons/hicolor/256x256/apps/dankos-logo.png airootfs/usr/share/dankos/boot/limine-dankos-spawn-1920x1080.png airootfs/usr/share/wallpapers/DankOSCyberShrine/contents/images/3840x2160.png airootfs/etc/skel/Desktop/calamares.desktop airootfs/etc/skel/.config/kwinrulesrc limine/limine.conf pacman.conf airootfs/etc/xdg/kglobalshortcutsrc airootfs/etc/xdg/kwinrc airootfs/usr/share/dankos/keybinds/defaults.toml airootfs/usr/share/applications/dankos-keybinds-overlay.desktop airootfs/etc/xdg/autostart/dankos-keybinds-migrate.desktop airootfs/usr/local/bin/dankos-keybinds-sync airootfs/usr/lib/systemd/user/dank-builder-setup.service; do
  check "shared core present: ${shared}" has_file "${shared}"
done
shared_wallpapers="$(find "${OUT_PROFILE}/airootfs/usr/share/wallpapers" -mindepth 1 -maxdepth 1 -type d | wc -l)"
check "all 9 shared wallpapers present (found ${shared_wallpapers})" test "${shared_wallpapers}" -eq 9

for imm in airootfs/etc/os-release airootfs/etc/dankos/immutable.conf airootfs/etc/arkdep/config airootfs/etc/arkdep/arkdep-build.toml airootfs/etc/arkdep/targets/amd.env airootfs/etc/arkdep/targets/nvidia.env airootfs/etc/calamares/settings.conf airootfs/etc/calamares/modules/shellprocess-immutable.conf airootfs/etc/calamares/branding/dank-os/branding.desc airootfs/etc/systemd/user/dankos-immutable-update-check.timer airootfs/etc/systemd/user/dankos-immutable-update-check.service airootfs/usr/share/applications/dankos-immutable-update.desktop airootfs/etc/initcpio/hooks/dankos_immutable airootfs/etc/initcpio/install/dankos_immutable airootfs/etc/mkinitcpio.conf.d/90-dankos-immutable.conf; do
  check "immutable asset present: ${imm}" has_file "${imm}"
done

for bin in airootfs/usr/local/bin/dankos-immutable-update airootfs/usr/local/bin/dankos-arkdep-limine-sync airootfs/usr/local/bin/dankos-install-immutable airootfs/usr/local/bin/dankos-setup-handheld airootfs/usr/local/bin/dankos-imac-setup airootfs/usr/local/bin/dankos-pkg-helper airootfs/usr/local/bin/dankos-dankbot airootfs/usr/local/bin/dankos-dankbot-autostart airootfs/usr/local/bin/dankos-dankbot-invite airootfs/usr/local/bin/dankos-dankbot-route airootfs/usr/local/bin/dankos-dankbot-setup; do
  check "immutable executable present: ${bin}" has_exec "${bin}"
done

check "os-release branded for DankOS Immutable" grep -q '^NAME="DankOS Immutable"' "${OUT_PROFILE}/airootfs/etc/os-release"
check "immutable auto-updater timer enabled" test "$(readlink "${OUT_PROFILE}/airootfs/etc/systemd/user/timers.target.wants/dankos-immutable-update-check.timer")" = "../dankos-immutable-update-check.timer"
check "immutable updater preset enabled" grep -q 'enable dankos-immutable-update-check.timer' "${OUT_PROFILE}/airootfs/usr/lib/systemd/user-preset/90-dankos-immutable-update.preset"
check "signed update sources default on" grep -q 'image_stream_enabled=true' "${OUT_PROFILE}/airootfs/etc/dankos/update.conf"
check "mutable auto-updater timer symlink removed" no_path airootfs/etc/systemd/user/timers.target.wants/dankos-update-check.timer
check "mutable updater desktop file replaced" no_path airootfs/usr/share/applications/dankos-update.desktop
check "mutable rollback desktop file replaced" no_path airootfs/usr/share/applications/dankos-update-rollback.desktop
check "immutable rollback desktop present" has_file airootfs/usr/share/applications/dankos-immutable-update-rollback.desktop
check "immutable updater tray autostart removed" no_path airootfs/etc/xdg/autostart/dankos-update-tray.desktop
check "Calamares wired to shellprocess@immutable" grep -q 'shellprocess@immutable' "${OUT_PROFILE}/airootfs/etc/calamares/settings.conf"
check "Calamares immutable step runs dankos-install-immutable" grep -qx '  - command: "/usr/local/bin/dankos-install-immutable"' "${OUT_PROFILE}/airootfs/etc/calamares/modules/shellprocess-immutable.conf"
check "immutable installer usage names dankos-install-immutable" grep -q '^Usage: dankos-install-immutable' "${OUT_PROFILE}/airootfs/usr/local/bin/dankos-install-immutable"
check "no truncated installer named n" no_path airootfs/usr/local/bin/n
check "immutable.conf names dankos-install-immutable" grep -q 'dankos-install-immutable' "${OUT_PROFILE}/airootfs/etc/dankos/immutable.conf"
check "installed pacman.conf omits unpublished [dankos] repo" bash -c "! grep -q '^\\[dankos\\]' '${OUT_PROFILE}/airootfs/etc/pacman.conf'"
check "desktop audio priority helper present" has_exec "airootfs/usr/local/bin/dankos-audio-priority"
check "PAM restore helper present" has_exec "airootfs/usr/local/bin/dankos-restore-pam"
check "image customize restores vendor PAM files" grep -q 'dankos-restore-pam' "${OUT_PROFILE}/airootfs/root/customize_airootfs.sh"
check "install cleanup restores vendor PAM files" grep -q 'dankos-restore-pam' "${OUT_PROFILE}/airootfs/usr/local/bin/dankos-cleanup-live"
check "profile ships no SDDM autologin for root" bash -c "! grep -Rqs '^User=root$' '${OUT_PROFILE}/airootfs/etc/sddm.conf.d'"
check "profile ships no masking polkit PAM override" no_path airootfs/etc/pam.d/polkit-1
LIMINE_CHECK_DIR="$(mktemp -d)"
mkdir -p "${LIMINE_CHECK_DIR}/boot" "${LIMINE_CHECK_DIR}/deployments/dankos-initial/rootfs"
LIMINE_DRY_RUN="$("${OUT_PROFILE}/airootfs/usr/local/bin/dankos-arkdep-limine-sync" --dry-run --boot-dir "${LIMINE_CHECK_DIR}/boot" --deployments-dir "${LIMINE_CHECK_DIR}/deployments" --limine-conf "${LIMINE_CHECK_DIR}/boot/limine.conf" --root-uuid 11111111-1111-1111-1111-111111111111 --kernel linux)"
fresh_limine_default_is_rw() { grep -q 'rootflags=subvol=/@ rw' <<< "${LIMINE_DRY_RUN}"; }
fresh_limine_default_is_not_ro_baseline() { ! grep -q 'DankOS Immutable (dankos-initial)' <<< "${LIMINE_DRY_RUN}"; }
check "fresh Immutable Limine default is rw /@" fresh_limine_default_is_rw
check "fresh Immutable Limine default is not the read-only baseline" fresh_limine_default_is_not_ro_baseline
rm -rf "${LIMINE_CHECK_DIR}"
check "Limine live menu branded for DankOS Immutable" grep -q 'DankOS Immutable Live & Installer' "${OUT_PROFILE}/limine/limine.conf"
check "partition.conf defines /@var subvolume" grep -q 'subvolume: /@var' "${OUT_PROFILE}/airootfs/etc/calamares/modules/partition.conf"
check "mount.conf defines /@var subvolume" grep -q 'subvolume: /@var' "${OUT_PROFILE}/airootfs/etc/calamares/modules/mount.conf"
check "archiso.conf excludes kms hook" bash -c "! grep -qw 'kms' '${OUT_PROFILE}/airootfs/etc/mkinitcpio.conf.d/archiso.conf'"
check "dankos-immutable-initrd present" has_exec "airootfs/usr/local/bin/dankos-immutable-initrd"
check "dankos-immutable-ro.service present" has_file "airootfs/usr/lib/systemd/system/dankos-immutable-ro.service"
check "dankos-cleanup-live omits ALL_config" bash -c "! grep -q '^ALL_config=' '${OUT_PROFILE}/airootfs/usr/local/bin/dankos-cleanup-live'"
check "SDDM configured for Wayland greeter" grep -qx 'DisplayServer=wayland' "${OUT_PROFILE}/airootfs/etc/sddm.conf.d/10-dankos-theme.conf"
check "live autologin uses Plasma Wayland session name" grep -qx 'Session=plasma' "${OUT_PROFILE}/airootfs/etc/sddm.conf.d/autologin.conf"
check "performance sysctl vendor file present" test -f "${OUT_PROFILE}/airootfs/usr/lib/sysctl.d/90-dankos-performance.conf"
check "Game Mode shortcut uses Steam icon" grep -qx 'Icon=steam' "${OUT_PROFILE}/airootfs/usr/share/applications/dankos-gamemode.desktop"
check "Plasma taskbar pins Game Mode shortcut" grep -q 'applications:dankos-gamemode.desktop' "${OUT_PROFILE}/airootfs/usr/share/plasma/look-and-feel/org.dankos.desktop/contents/layouts/org.kde.plasma.desktop-layout.js"

for p in plasma-desktop plasma-pa pavucontrol sddm konsole limine btrfs-progs flatpak libnotify steam gamescope ollama ollama-vulkan python wl-clipboard inputplumber steam-devices bluez power-profiles-daemon fuse2 lutris goverlay protontricks lact archlinux-appstream-data virt-manager qemu-desktop libvirt edk2-ovmf vulkan-tools vulkan-radeon lib32-vulkan-radeon vulkan-intel lib32-vulkan-intel lib32-nvidia-utils scx-scheds util-linux; do
  check "package present: ${p}" pkg_present "${p}"
done
check "firefox absent (Brave only)" pkg_absent "fire""fox"
check "no third-party distro repo in pacman.conf" bash -c "! grep -iE 'cachy''os' '${OUT_PROFILE}/pacman.conf' | grep -vq '^#'"

if [[ "${fail}" -ne 0 ]]; then
  die "Immutable profile checks failed"
fi
echo "OK: Immutable profile assembled and verified."
