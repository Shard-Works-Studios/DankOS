#!/usr/bin/env bash
# Compiles unofficial community gaming kernels for DankOS directly from
# upstream CachyOS/linux-cachyos open-source PKGBUILDs:
#   - desktop: linux-cachyos (BORE scheduler for desktop/RTX 3060)
#   - deckify: linux-cachyos-deckify (Steam Deck / handheld optimizations)
#
# Policy notice: DankOS NEVER ships CachyOS binary repositories, mirrors, or
# branding. These are clearly labeled unofficial community source builds.
#
# Usage:
#   ./packaging/kernels/build-kernels.sh --target desktop
#   ./packaging/kernels/build-kernels.sh --target deckify
#   ./packaging/kernels/build-kernels.sh --target both
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out/dankos-kernels}"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/work/kernel-build}"
BUILDER_USER="${BUILDER_USER:-builder}"
TARGET="desktop"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      TARGET="$2"
      shift 2
      ;;
    *)
      echo "error: unknown argument '$1'" >&2
      exit 2
      ;;
  esac
done

case "${TARGET}" in
  desktop) KERNEL_DIRS=("linux-cachyos") ;;
  deckify) KERNEL_DIRS=("linux-cachyos-deckify") ;;
  both)    KERNEL_DIRS=("linux-cachyos" "linux-cachyos-deckify") ;;
  *)
    echo "error: --target must be desktop, deckify, or both (got '${TARGET}')" >&2
    exit 2
    ;;
esac

setup_builder() {
  pacman -Syu --noconfirm --needed base-devel git sudo bc cpio gettext libelf pahole perl python tar xz zstd
  if ! id -u "${BUILDER_USER}" >/dev/null 2>&1; then
    useradd -m -G wheel -s /bin/bash "${BUILDER_USER}"
  fi
  echo "${BUILDER_USER} ALL=(ALL) NOPASSWD: ALL" > "/etc/sudoers.d/99-${BUILDER_USER}"
  chmod 0440 "/etc/sudoers.d/99-${BUILDER_USER}"
}

run_as_builder() {
  if [[ "$(id -u)" -eq 0 ]]; then
    su - "${BUILDER_USER}" -c "$1"
  else
    bash -euo pipefail -c "$1"
  fi
}

if [[ "$(id -u)" -eq 0 ]]; then
  setup_builder
fi

rm -rf "${WORK_DIR}"
mkdir -p "${WORK_DIR}" "${OUT_DIR}"

echo "==> Cloning upstream linux-cachyos PKGBUILDs..."
git clone --depth 1 https://github.com/CachyOS/linux-cachyos.git "${WORK_DIR}/linux-cachyos-src"
if [[ "$(id -u)" -eq 0 ]]; then
  chown -R "${BUILDER_USER}:${BUILDER_USER}" "${WORK_DIR}"
fi

for kdir in "${KERNEL_DIRS[@]}"; do
  kpath="${WORK_DIR}/linux-cachyos-src/${kdir}"
  if [[ ! -f "${kpath}/PKGBUILD" ]]; then
    echo "error: PKGBUILD not found in ${kpath}" >&2
    exit 1
  fi
  echo "==> Building unofficial community kernel from source: ${kdir}"
  run_as_builder "cd '${kpath}' && _use_auto_optimization=no _cpusched=bore _use_llvm_lto=none makepkg -s --noconfirm --needed --skippgpcheck"
  find "${kpath}" -maxdepth 1 -type f -name '*.pkg.tar.*' ! -name '*.sig' -exec cp -v {} "${OUT_DIR}/" \;
done

cat > "${OUT_DIR}/BUILD-NOTICE.txt" <<EOF
DankOS Unofficial Community Kernel Build
========================================
Target: ${TARGET}
Built from upstream open-source PKGBUILDs (https://github.com/CachyOS/linux-cachyos).
This is an independent, unofficial community build for DankOS by Shard Works Studios.
It is not affiliated with, endorsed by, or distributed from CachyOS binary repositories.
EOF

(
  cd "${OUT_DIR}"
  sha256sum ./*.pkg.tar.* > SHA256SUMS
)

echo "OK: Kernel packages ready in ${OUT_DIR}."
