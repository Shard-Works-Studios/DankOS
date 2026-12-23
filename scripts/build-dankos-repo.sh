#!/usr/bin/env bash
# Builds DankOS custom, AUR, and source-compiled packages into a local pacman
# repository (out/dankos-repo/dankos.db.tar.zst).
#
# Designed to run inside an archlinux:latest container. Never pulls binary
# packages from CachyOS repositories; chwd is compiled directly from upstream
# source as an unofficial community build.
#
# Usage:
#   ./scripts/build-dankos-repo.sh
#   ./scripts/build-dankos-repo.sh --packages dankos-welcome,brave-bin,limine-snapper-sync
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out/dankos-repo}"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/work/pkg-build}"
BUILDER_USER="${BUILDER_USER:-builder}"
BUILD_PACKAGES="${BUILD_PACKAGES:-all}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --packages)
      BUILD_PACKAGES="$2"
      shift 2
      ;;
    *)
      echo "error: unknown argument '$1'" >&2
      exit 2
      ;;
  esac
done

DEFAULT_PACKAGES=(
  dankos-welcome
  brave-bin
  limine-snapper-sync
  calamares
  chwd
  gamescope-session-git
  gamescope-session-steam-git
  holo-plymouth-themes
  jupiter-hw-support
  inputplumber-bin
)

if [[ "${BUILD_PACKAGES}" == "all" ]]; then
  TARGETS=("${DEFAULT_PACKAGES[@]}")
else
  IFS=',' read -r -a TARGETS <<< "${BUILD_PACKAGES}"
fi

setup_builder() {
  pacman -Syu --noconfirm --needed base-devel git sudo rust cargo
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

copy_built_packages() {
  local stage="$1"
  find "${stage}" -maxdepth 1 -type f -name '*.pkg.tar.*' ! -name '*.sig' ! -name '*-debug-*.pkg.tar.*' -exec cp -v {} "${OUT_DIR}/" \;
}

install_built_dep() {
  local stage="$1"
  local pkgs=()
  while IFS= read -r -d '' f; do
    pkgs+=("${f}")
  done < <(find "${stage}" -maxdepth 1 -type f -name '*.pkg.tar.*' ! -name '*.sig' ! -name '*-debug-*.pkg.tar.*' -print0)

  if [[ "${#pkgs[@]}" -gt 0 ]]; then
    pacman -U --noconfirm --needed "${pkgs[@]}"
  fi
}

build_local_dankos_welcome() {
  local stage="${WORK_DIR}/dankos-welcome"
  rm -rf "${stage}"
  mkdir -p "${stage}"
  cp "${REPO_ROOT}/packaging/dankos-welcome/PKGBUILD" "${stage}/PKGBUILD"
  if [[ "$(id -u)" -eq 0 ]]; then
    chown -R "${BUILDER_USER}:${BUILDER_USER}" "${stage}"
  fi
  run_as_builder "cd '${stage}' && DANKOS_REPO_ROOT='${REPO_ROOT}' makepkg -s --noconfirm --needed"
  copy_built_packages "${stage}"
}

build_aur_package() {
  local pkg="$1"
  local stage="${WORK_DIR}/aur-${pkg}"
  rm -rf "${stage}"
  git clone --depth 1 "https://aur.archlinux.org/${pkg}.git" "${stage}"
  if [[ "$(id -u)" -eq 0 ]]; then
    chown -R "${BUILDER_USER}:${BUILDER_USER}" "${stage}"
  fi
  run_as_builder "cd '${stage}' && makepkg -s --noconfirm --needed --skippgpcheck"
  copy_built_packages "${stage}"

  # Install AUR packages that later targets in this build depend on
  case "${pkg}" in
    gamescope-session-git|holo-plymouth-themes)
      install_built_dep "${stage}"
      ;;
  esac
}

build_chwd_from_source() {
  # Unofficial community build compiled from upstream CachyOS/chwd source.
  # Zero CachyOS binary repositories or branding are added to DankOS.
  local stage="${WORK_DIR}/chwd"
  rm -rf "${stage}"
  mkdir -p "${stage}"
  cp "${REPO_ROOT}/packaging/chwd/PKGBUILD" "${stage}/PKGBUILD"
  if [[ "$(id -u)" -eq 0 ]]; then
    chown -R "${BUILDER_USER}:${BUILDER_USER}" "${stage}"
  fi
  run_as_builder "cd '${stage}' && makepkg -s --noconfirm --needed --skippgpcheck"
  copy_built_packages "${stage}"
}

if [[ "$(id -u)" -eq 0 ]]; then
  setup_builder
fi

mkdir -p "${WORK_DIR}" "${OUT_DIR}"
if [[ "$(id -u)" -eq 0 ]]; then
  chown -R "${BUILDER_USER}:${BUILDER_USER}" "${WORK_DIR}"
fi

for pkg in "${TARGETS[@]}"; do
  echo "==> Building package: ${pkg}"
  case "${pkg}" in
    dankos-welcome)
      build_local_dankos_welcome
      ;;
    chwd)
      build_chwd_from_source
      ;;
    *)
      build_aur_package "${pkg}"
      ;;
  esac
done

shopt -s nullglob
PKG_FILES=("${OUT_DIR}"/*.pkg.tar.*)
shopt -u nullglob

if [[ "${#PKG_FILES[@]}" -eq 0 ]]; then
  echo "error: no built packages found in ${OUT_DIR}" >&2
  exit 1
fi

echo "==> Indexing local pacman repository in ${OUT_DIR}..."
repo-add "${OUT_DIR}/dankos.db.tar.zst" "${PKG_FILES[@]}"
(
  cd "${OUT_DIR}"
  sha256sum ./*.pkg.tar.* dankos.db.tar.zst > SHA256SUMS
)

echo "OK: DankOS local repo ready at ${OUT_DIR} (${#PKG_FILES[@]} package file(s))."
