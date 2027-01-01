#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE_DIR="${PROFILE_DIR:-${REPO_ROOT}/editions/calamares-iso/archiso-profile}"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/work}"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out}"
LOCAL_REPO_DIR="${LOCAL_REPO_DIR:-${OUT_DIR}/dankos-repo}"
LIMINE_SHARE="/usr/share/limine"

if [[ -z "${SKIP_KDE_PACKAGE_SYNC_CHECK:-}" ]]; then
  "${REPO_ROOT}/scripts/sync-iso-packages.sh" --check
fi

if ! command -v mkarchiso >/dev/null 2>&1 || ! command -v limine >/dev/null 2>&1; then
  if command -v docker >/dev/null 2>&1; then
    echo "mkarchiso or limine not found locally — launching archlinux:latest build container..."
    exec docker run --rm --privileged \
      -v "${REPO_ROOT}:/build" \
      -e PROFILE_DIR -e SKIP_KDE_PACKAGE_SYNC_CHECK -e EDITION_LABEL -e WORK_DIR -e OUT_DIR \
      -w /build \
      archlinux:latest \
      bash -euo pipefail -c '
        pacman -Syu --noconfirm archiso limine rust cmake gcc clang make git python squashfs-tools curl
        ./scripts/build-iso.sh
      '
  fi
  echo "error: mkarchiso/limine not found and docker is unavailable." >&2
  exit 1
fi

rm -rf "${WORK_DIR}"
mkdir -p "${WORK_DIR}" "${OUT_DIR}"

BUILD_PROFILE="${WORK_DIR}/staged-profile"
cp -a "${PROFILE_DIR}" "${BUILD_PROFILE}"

if ! command -v cargo >/dev/null 2>&1; then
  if command -v pacman >/dev/null 2>&1 && [[ "$(id -u)" -eq 0 ]]; then
    pacman -S --noconfirm --needed rust cmake gcc clang make git python squashfs-tools curl
  else
    echo "error: cargo is required to build DankOS ISO tools." >&2
    exit 1
  fi
fi
if command -v pacman >/dev/null 2>&1 && [[ "$(id -u)" -eq 0 ]]; then
  pacman -S --noconfirm --needed cmake gcc clang make git python squashfs-tools curl
fi

GPU_DETECT_DIR="${REPO_ROOT}/tools/dankos-gpu-detect"
echo "Building dankos-gpu-detect (release)..."
cargo build --release --locked --manifest-path "${GPU_DETECT_DIR}/Cargo.toml"
install -Dm755 "${GPU_DETECT_DIR}/target/release/dankos-gpu-detect" "${BUILD_PROFILE}/airootfs/usr/local/bin/dankos-gpu-detect"

GAMEMODE_DIR="${REPO_ROOT}/tools/dankos-gamemode"
echo "Building dankos-gamemode (release)..."
cargo build --release --manifest-path "${GAMEMODE_DIR}/Cargo.toml"
install -Dm755 "${GAMEMODE_DIR}/target/release/dankos-gamemode" "${BUILD_PROFILE}/airootfs/usr/lib/dankos/dankos-gamemode"

KEYBINDS_DIR="${REPO_ROOT}/tools/dankos-keybinds"
echo "Building dankos-keybinds (release)..."
cargo build --release --locked --features gui --manifest-path "${KEYBINDS_DIR}/Cargo.toml"
install -Dm755 "${KEYBINDS_DIR}/target/release/dankos-keybinds" "${BUILD_PROFILE}/airootfs/usr/local/bin/dankos-keybinds"
if [[ "$(readlink "${BUILD_PROFILE}/airootfs/usr/lib/systemd/user-environment-generators/30-dankos-kwin-drm")" != "../../../local/bin/dankos-gpu-detect" ]]; then
  echo "error: 30-dankos-kwin-drm generator symlink is missing from the staged profile." >&2
  exit 1
fi

COPILOT_DIR="${REPO_ROOT}/tools/dankos-copilotd"
echo "Building dankos-copilotd (release)..."
cargo build --release --locked --manifest-path "${COPILOT_DIR}/Cargo.toml"
install -Dm755 "${COPILOT_DIR}/target/release/dankos-copilotd" "${BUILD_PROFILE}/airootfs/usr/local/bin/dankos-copilotd"

VOICE_DIR="${REPO_ROOT}/tools/dankos-voice"
echo "Building dankos-voice (release)..."
"${REPO_ROOT}/scripts/build-dankos-voice.sh" release
"${REPO_ROOT}/scripts/check-voice-no-avx512.sh" "${VOICE_DIR}/target/release/dankos-voice"
install -Dm755 "${VOICE_DIR}/target/release/dankos-voice" "${BUILD_PROFILE}/airootfs/usr/local/bin/dankos-voice"

UPDATE_DIR="${REPO_ROOT}/tools/dankos-update"
echo "Building dankos-update (release)..."
RUSTFLAGS="-C target-cpu=x86-64-v2" cargo build --release --locked --manifest-path "${UPDATE_DIR}/Cargo.toml"
install -Dm755 "${UPDATE_DIR}/target/release/dankos-update" "${BUILD_PROFILE}/airootfs/usr/lib/dankos/dankos-update"

for required in \
  airootfs/usr/local/bin/dankos-copilotd \
  airootfs/usr/local/bin/dankos-voice \
  airootfs/usr/lib/dankos/dankos-update \
  airootfs/usr/local/bin/dankos-update \
  airootfs/usr/local/bin/dankos-pacman-keyring \
  airootfs/usr/lib/systemd/user/dankos-copilotd.service \
  airootfs/usr/lib/systemd/user/dankos-voice.service \
  airootfs/usr/lib/systemd/user/dankos-voice.socket \
  airootfs/usr/lib/systemd/user/dankos-voice-fetch.service \
  airootfs/etc/systemd/user/graphical-session.target.wants/dankos-copilotd.service \
  airootfs/etc/systemd/user/graphical-session.target.wants/dankos-voice.socket \
  airootfs/etc/systemd/user/graphical-session.target.wants/dankos-voice-fetch.service \
  airootfs/usr/lib/systemd/user/dankos-grokbot.service \
  airootfs/usr/local/bin/dankos-grokbot-enable \
  airootfs/etc/systemd/user/graphical-session.target.wants/dankos-grokbot.service \
  airootfs/etc/udev/rules.d/70-dankos-copilot.rules \
  airootfs/etc/skel/.config/dankos/copilot.toml \
  airootfs/etc/xdg/kwalletrc
do
  if [[ ! -e "${BUILD_PROFILE}/${required}" && ! -L "${BUILD_PROFILE}/${required}" ]]; then
    echo "error: staged profile is missing ${required}" >&2
    exit 1
  fi
done

if [[ -f "${LOCAL_REPO_DIR}/dankos.db.tar.zst" ]]; then
  echo "Local DankOS repo detected at ${LOCAL_REPO_DIR} — enabling [dankos] in staged profile..."

  cat >> "${BUILD_PROFILE}/pacman.conf" <<EOF

[dankos]
SigLevel = Optional TrustAll
Server = file://${LOCAL_REPO_DIR}
EOF

  tar -tf "${LOCAL_REPO_DIR}/dankos.db.tar.zst" \
    | awk -F/ 'NF >= 2 && $2 == "desc" { print $1 }' \
    | sed -E 's/-[^-]+-[^-]+$//' \
    | LC_ALL=C sort -u >> "${BUILD_PROFILE}/packages.x86_64"
fi

iso_name=""
iso_version=""
iso_label=""
iso_application=""
iso_publisher=""
install_dir=""
arch=""
declare -A file_permissions=()
# shellcheck source=/dev/null
source "${BUILD_PROFILE}/profiledef.sh"
if [[ ${#file_permissions[@]} -eq 0 ]]; then
  echo "error: profiledef.sh did not define file_permissions" >&2
  exit 1
fi

"${REPO_ROOT}/scripts/fetch-freefall.sh" "${BUILD_PROFILE}/airootfs"
"${REPO_ROOT}/integrations/dank-builder/freefall/apply-port.sh" "${BUILD_PROFILE}/airootfs/opt/dankos/freefall"
"${REPO_ROOT}/scripts/fetch-hermes.sh" "${BUILD_PROFILE}/airootfs/opt/dankos/hermes"

freefall_exec_count=0
while IFS= read -r -d '' bin; do
  rel="${bin#"${BUILD_PROFILE}/airootfs"}"
  printf 'file_permissions[%q]="0:0:755"\n' "${rel}" >> "${BUILD_PROFILE}/profiledef.sh"
  freefall_exec_count=$((freefall_exec_count + 1))
done < <(find "${BUILD_PROFILE}/airootfs/opt/dankos/freefall" -type f -perm /111 -print0 | LC_ALL=C sort -z)
echo "Registered ${freefall_exec_count} Freefall executable(s) in staged profiledef.sh."

echo "Building DankOS ${EDITION_LABEL:-Edition A} rootfs & kernel via mkarchiso from ${BUILD_PROFILE}..."
mkarchiso -v -m netboot -w "${WORK_DIR}/archiso" -o "${WORK_DIR}/netboot-out" "${BUILD_PROFILE}"

ISO_STAGE_DIR="${WORK_DIR}/archiso/iso"
if [[ ! -f "${ISO_STAGE_DIR}/${install_dir}/${arch}/airootfs.sfs" ]]; then
  echo "error: expected ${ISO_STAGE_DIR}/${install_dir}/${arch}/airootfs.sfs after mkarchiso" >&2
  exit 1
fi

AIROOTFS_DIR="${WORK_DIR}/archiso/${arch}/airootfs"
SYNC_SRC="/var/lib/pacman/sync"
SYNC_DST="${AIROOTFS_DIR}/var/lib/pacman/sync"
if [[ ! -d "${AIROOTFS_DIR}" ]]; then
  echo "error: mkarchiso airootfs is missing at ${AIROOTFS_DIR}" >&2
  exit 1
fi
install -d -m 0755 "${SYNC_DST}"
for db in core extra multilib; do
  if [[ ! -f "${SYNC_SRC}/${db}.db" ]]; then
    echo "error: build host is missing pacman sync database ${SYNC_SRC}/${db}.db" >&2
    exit 1
  fi
  install -m 0644 "${SYNC_SRC}/${db}.db" "${SYNC_DST}/${db}.db"
  if [[ -f "${SYNC_SRC}/${db}.db.sig" ]]; then
    install -m 0644 "${SYNC_SRC}/${db}.db.sig" "${SYNC_DST}/${db}.db.sig"
  fi
done
if [[ ! -f "${AIROOTFS_DIR}/etc/pam.d/polkit-1" ]]; then
  echo "error: airootfs is missing /etc/pam.d/polkit-1" >&2
  exit 1
fi
if ! grep -q 'include[[:space:]]\+system-auth' "${AIROOTFS_DIR}/etc/pam.d/polkit-1"; then
  echo "error: airootfs /etc/pam.d/polkit-1 does not include system-auth" >&2
  exit 1
fi
if grep -Rqs '^User=root$' "${AIROOTFS_DIR}/etc/sddm.conf.d"; then
  echo "error: airootfs ships an SDDM autologin for User=root" >&2
  exit 1
fi

echo "Restoring pacman sync databases into the live airootfs after mkarchiso cleanup..."
mksquashfs "${AIROOTFS_DIR}" "${ISO_STAGE_DIR}/${install_dir}/${arch}/airootfs.sfs" \
  -noappend -comp zstd -Xcompression-level 15 -b 1M
(
  cd "${ISO_STAGE_DIR}/${install_dir}/${arch}"
  sha512sum airootfs.sfs > airootfs.sha512
)

echo "Staging Limine UEFI + BIOS bootloader files..."
install -d -m 0755 "${ISO_STAGE_DIR}/boot/limine" "${ISO_STAGE_DIR}/EFI/BOOT"
install -m 0644 "${LIMINE_SHARE}/limine-bios.sys" "${ISO_STAGE_DIR}/boot/limine/"
install -m 0644 "${LIMINE_SHARE}/limine-bios-cd.bin" "${ISO_STAGE_DIR}/boot/limine/"
install -m 0644 "${LIMINE_SHARE}/limine-uefi-cd.bin" "${ISO_STAGE_DIR}/boot/limine/"
install -m 0644 "${LIMINE_SHARE}/BOOTX64.EFI" "${ISO_STAGE_DIR}/EFI/BOOT/"
if [[ -f "${LIMINE_SHARE}/BOOTIA32.EFI" ]]; then
  install -m 0644 "${LIMINE_SHARE}/BOOTIA32.EFI" "${ISO_STAGE_DIR}/EFI/BOOT/"
fi

LIMINE_WALLPAPER="${BUILD_PROFILE}/airootfs/usr/share/dankos/boot/limine-dankos-spawn-1920x1080.png"
if [[ -f "${LIMINE_WALLPAPER}" ]]; then
  install -Dm644 "${LIMINE_WALLPAPER}" "${ISO_STAGE_DIR}/boot/dankos/limine-dankos-spawn-1920x1080.png"
fi

sed "s|%INSTALL_DIR%|${install_dir}|g;
     s|%ARCH%|${arch}|g;
     s|%ARCHISO_LABEL%|${iso_label}|g" \
  "${BUILD_PROFILE}/limine/limine.conf" > "${ISO_STAGE_DIR}/boot/limine/limine.conf"

install -d -m 0755 "${ISO_STAGE_DIR}/boot/grub"
cat > "${ISO_STAGE_DIR}/boot/grub/grub.cfg" <<EOF
insmod all_video
set gfxpayload=keep

menuentry "DankOS Live & Installer (x86_64)" {
  linux /${install_dir}/boot/${arch}/vmlinuz-linux archisobasedir=${install_dir} archisolabel=${iso_label} cow_spacesize=10G copytoram=auto module_blacklist=pcspkr,nouveau i915.modeset=1 amdgpu.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1 nvme_load=yes console=tty0
  initrd /${install_dir}/boot/${arch}/initramfs-linux.img
}

menuentry "DankOS Live & Installer (x86_64, Safe Graphics / nomodeset)" {
  linux /${install_dir}/boot/${arch}/vmlinuz-linux archisobasedir=${install_dir} archisolabel=${iso_label} cow_spacesize=10G copytoram=auto module_blacklist=pcspkr,nouveau,nvidia,nvidia_modeset,nvidia_uvm,nvidia_drm nomodeset nvme_load=yes console=tty0
  initrd /${install_dir}/boot/${arch}/initramfs-linux.img
}

menuentry "DankOS Live & Installer (x86_64, Verbose / Debug)" {
  linux /${install_dir}/boot/${arch}/vmlinuz-linux archisobasedir=${install_dir} archisolabel=${iso_label} cow_spacesize=10G copytoram=auto module_blacklist=pcspkr,nouveau i915.modeset=1 amdgpu.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1 nvme_load=yes console=ttyS0,115200n8 console=tty0
  initrd /${install_dir}/boot/${arch}/initramfs-linux.img
}
EOF

cat > "${ISO_STAGE_DIR}/boot/grub/loopback.cfg" <<EOF
insmod all_video
set gfxpayload=keep

search --no-floppy --set=archiso_img_dev --file "\${iso_path}"
probe --set archiso_img_dev_uuid --fs-uuid "\${archiso_img_dev}"

menuentry "DankOS Live & Installer (x86_64)" {
  linux /${install_dir}/boot/${arch}/vmlinuz-linux archisobasedir=${install_dir} img_dev=UUID=\${archiso_img_dev_uuid} img_loop="\${iso_path}" cow_spacesize=10G copytoram=auto module_blacklist=pcspkr,nouveau i915.modeset=1 amdgpu.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1 nvme_load=yes console=tty0
  initrd /${install_dir}/boot/${arch}/initramfs-linux.img
}

menuentry "DankOS Live & Installer (x86_64, Safe Graphics / nomodeset)" {
  linux /${install_dir}/boot/${arch}/vmlinuz-linux archisobasedir=${install_dir} img_dev=UUID=\${archiso_img_dev_uuid} img_loop="\${iso_path}" cow_spacesize=10G copytoram=auto module_blacklist=pcspkr,nouveau,nvidia,nvidia_modeset,nvidia_uvm,nvidia_drm nomodeset nvme_load=yes console=tty0
  initrd /${install_dir}/boot/${arch}/initramfs-linux.img
}

menuentry "DankOS Live & Installer (x86_64, Verbose / Debug)" {
  linux /${install_dir}/boot/${arch}/vmlinuz-linux archisobasedir=${install_dir} img_dev=UUID=\${archiso_img_dev_uuid} img_loop="\${iso_path}" cow_spacesize=10G copytoram=auto module_blacklist=pcspkr,nouveau i915.modeset=1 amdgpu.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1 nvme_load=yes console=ttyS0,115200n8 console=tty0
  initrd /${install_dir}/boot/${arch}/initramfs-linux.img
}
EOF

ISO_PATH="${OUT_DIR}/${iso_name}-${iso_version}-${arch}.iso"
rm -f "${ISO_PATH}" "${ISO_PATH}.sha256"

echo "Assembling hybrid UEFI + BIOS Limine ISO at ${ISO_PATH}..."
xorriso -as mkisofs \
  -R -r -J \
  -V "${iso_label}" \
  -A "${iso_application}" \
  -publisher "${iso_publisher}" \
  -b boot/limine/limine-bios-cd.bin \
  -no-emul-boot -boot-load-size 4 -boot-info-table \
  -hfsplus -apm-block-size 2048 \
  --efi-boot boot/limine/limine-uefi-cd.bin \
  -efi-boot-part --efi-boot-image --protective-msdos-label \
  "${ISO_STAGE_DIR}" -o "${ISO_PATH}"

limine bios-install "${ISO_PATH}"

(
  cd "${OUT_DIR}"
  sha256sum "$(basename "${ISO_PATH}")" > "$(basename "${ISO_PATH}").sha256"
)

echo "Built ISO: ${ISO_PATH}"
cat "${ISO_PATH}.sha256"
