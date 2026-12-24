#!/usr/bin/env bash
# Compiles unofficial community gaming kernels for DankOS directly from
# upstream CachyOS/linux-cachyos open-source PKGBUILDs:
#   - desktop: linux-cachyos (BORE scheduler, RTX 3060 desktop)
#   - deckify: linux-cachyos-deckify (Steam Deck / handheld optimizations)
#
# Policy notice: DankOS NEVER ships CachyOS binary repositories, mirrors, or
# branding. These are clearly labeled unofficial community source builds
# (CachyOS Trademark Policy, section 3.1 "Community Packages").
#
# Usage:
#   ./packaging/kernels/build-kernels.sh --target desktop|deckify|both
# Environment:
#   PROCESSOR_OPT  generic_v3 (default), generic_v2, generic_v1, generic_v4, zen4, native
#   LTO_MODE       none (default), thin, full, thin-dist
#   VERIFY_PGP     yes (default) verifies upstream source signature; no = --skippgpcheck
#   OUT_DIR, WORK_DIR, BUILDER_USER
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out/dankos-kernels}"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/work/kernel-build}"
BUILDER_USER="${BUILDER_USER:-builder}"
PROCESSOR_OPT="${PROCESSOR_OPT:-generic_v3}"
LTO_MODE="${LTO_MODE:-none}"
VERIFY_PGP="${VERIFY_PGP:-yes}"
TARGET="desktop"

# Upstream signing keys listed in the linux-cachyos PKGBUILD (validpgpkeys)
UPSTREAM_KEYS=(
  E18447AC260021D31F3FF6C4C8A2A4774B8B63C4  # Eric Naim
  E8B9AA39F054E30E8290D492C3C4820857F654FE  # Peter Jung
  FA8F4EED8E0A3C02E087A18E886DC30D41BCA90F  # Peter Jung
)

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target) TARGET="$2"; shift 2 ;;
    *) echo "error: unknown argument '$1'" >&2; exit 2 ;;
  esac
done

case "${TARGET}" in
  desktop) KERNEL_DIRS=("linux-cachyos") ;;
  deckify) KERNEL_DIRS=("linux-cachyos-deckify") ;;
  both)    KERNEL_DIRS=("linux-cachyos" "linux-cachyos-deckify") ;;
  *) echo "error: --target must be desktop, deckify, or both (got '${TARGET}')" >&2; exit 2 ;;
esac

case "${PROCESSOR_OPT}" in
  generic_v1|generic_v2|generic_v3|generic_v4|zen4|native) ;;
  *) echo "error: PROCESSOR_OPT '${PROCESSOR_OPT}' is not supported" >&2; exit 2 ;;
esac
case "${LTO_MODE}" in
  none|thin|full|thin-dist) ;;
  *) echo "error: LTO_MODE '${LTO_MODE}' is not supported" >&2; exit 2 ;;
esac

setup_builder() {
  # rust/rust-src/rust-bindgen: the 7.x CachyOS kernel builds Rust support.
  # clang/llvm/lld: only needed when LTO is on, harmless otherwise.
  pacman -Syu --noconfirm --needed base-devel git sudo bc cpio gettext libelf pahole perl python tar xz zstd \
    rust rust-src rust-bindgen clang llvm lld gnupg
  if ! id -u "${BUILDER_USER}" >/dev/null 2>&1; then
    useradd -m -G wheel -s /bin/bash "${BUILDER_USER}"
  fi
  echo "${BUILDER_USER} ALL=(ALL) NOPASSWD: ALL" > "/etc/sudoers.d/99-${BUILDER_USER}"
  chmod 0440 "/etc/sudoers.d/99-${BUILDER_USER}"
  # Keep makepkg packages compressed but fast to build (zstd -T0)
  sed -i "s/^COMPRESSZST=.*/COMPRESSZST=(zstd -c -T0 --ultra -20 -)/" /etc/makepkg.conf || true
}

run_as_builder() {
  if [[ "$(id -u)" -eq 0 ]]; then
    su - "${BUILDER_USER}" -c "$1"
  else
    bash -euo pipefail -c "$1"
  fi
}

import_upstream_keys() {
  echo "==> Importing upstream source signing keys..."
  for key in "${UPSTREAM_KEYS[@]}"; do
    run_as_builder "gpg --batch --keyserver keyserver.ubuntu.com --recv-keys ${key}" \
      || run_as_builder "gpg --batch --keyserver keys.openpgp.org --recv-keys ${key}"
  done
}

if [[ "$(id -u)" -eq 0 ]]; then
  setup_builder
fi

rm -rf "${WORK_DIR}"
mkdir -p "${WORK_DIR}" "${OUT_DIR}"

echo "==> Cloning upstream linux-cachyos PKGBUILDs (source recipes only, no CachyOS binary repo)..."
git clone --depth 1 https://github.com/CachyOS/linux-cachyos.git "${WORK_DIR}/linux-cachyos-src"
UPSTREAM_REV="$(git -C "${WORK_DIR}/linux-cachyos-src" rev-parse HEAD)"
if [[ "$(id -u)" -eq 0 ]]; then
  chown -R "${BUILDER_USER}:${BUILDER_USER}" "${WORK_DIR}"
fi

MAKEPKG_SIG_FLAG=""
if [[ "${VERIFY_PGP}" == "yes" ]]; then
  import_upstream_keys
else
  MAKEPKG_SIG_FLAG="--skippgpcheck"
fi

for kdir in "${KERNEL_DIRS[@]}"; do
  kpath="${WORK_DIR}/linux-cachyos-src/${kdir}"
  if [[ ! -f "${kpath}/PKGBUILD" ]]; then
    echo "error: PKGBUILD not found in ${kpath}" >&2
    exit 1
  fi
  echo "==> Building unofficial community kernel from source: ${kdir} (cpu=${PROCESSOR_OPT}, lto=${LTO_MODE})"
  # NOTE: _use_auto_optimization no longer exists upstream (checked at 22b77e2, Dec 22 2026).
  # With _processor_opt empty the PKGBUILD builds for the BUILD MACHINE cpu (native),
  # which on a GitHub runner can produce a kernel that will not boot on other CPUs.
  run_as_builder "cd '${kpath}' && _processor_opt='${PROCESSOR_OPT}' _cpusched=bore _use_llvm_lto='${LTO_MODE}' _build_debug=no _build_zfs=no _build_nvidia_open=no _build_nvidia_580xx=no _build_r8125=no makepkg -s --noconfirm --needed ${MAKEPKG_SIG_FLAG}"

  # Confirm the CPU target really landed in the built kernel config
  cfg="$(find "${kpath}/src" -maxdepth 2 -name .config | head -n1)"
  if [[ -n "${cfg}" && "${PROCESSOR_OPT}" == generic_v* ]]; then
    want="${PROCESSOR_OPT#generic_v}"
    got="$(grep -Po '^CONFIG_X86_64_VERSION=\K[0-9]+' "${cfg}" || true)"
    if [[ "${got}" != "${want}" ]]; then
      echo "error: expected CONFIG_X86_64_VERSION=${want}, got '${got}'" >&2
      exit 1
    fi
    echo "OK: CONFIG_X86_64_VERSION=${got}"
  fi

  find "${kpath}" -maxdepth 1 -type f -name '*.pkg.tar.*' ! -name '*.sig' -exec cp -v {} "${OUT_DIR}/" \;
  # Free space before the next kernel (source + object tree is several GB)
  rm -rf "${kpath}/src" "${kpath}/pkg"
  df -h "${WORK_DIR}" || true
done

cat > "${OUT_DIR}/BUILD-NOTICE.txt" <<EOF
DankOS Unofficial Community Kernel Build
========================================
Target: ${TARGET}
CPU optimization: ${PROCESSOR_OPT}
LTO: ${LTO_MODE}
Upstream recipe revision: CachyOS/linux-cachyos@${UPSTREAM_REV}
Built from upstream open-source PKGBUILDs (https://github.com/CachyOS/linux-cachyos).
This is an independent, unofficial community build for DankOS by Shard Works Studios.
It is not affiliated with, endorsed by, or distributed from CachyOS binary repositories.
EOF

(
  cd "${OUT_DIR}"
  sha256sum ./*.pkg.tar.* > SHA256SUMS
)
ls -lh "${OUT_DIR}"
echo "OK: Kernel packages ready in ${OUT_DIR}."
