#!/usr/bin/env bash
# Builds the DankOS Edition A (Calamares + Limine + Btrfs) live ISO via mkarchiso.
# Runs natively inside an Arch Linux environment (e.g. GitHub Actions archlinux:latest
# container) or automatically delegates to Docker when invoked on a non-Arch host.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE_DIR="${REPO_ROOT}/editions/calamares-iso/archiso-profile"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/work}"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out}"

# Ensure packages.x86_64 matches the shared manifests before building
"${REPO_ROOT}/scripts/sync-iso-packages.sh" --check

if ! command -v mkarchiso >/dev/null 2>&1; then
  if command -v docker >/dev/null 2>&1; then
    echo "mkarchiso not found locally — launching archlinux:latest build container..."
    exec docker run --rm --privileged       -v "${REPO_ROOT}:/build"       -w /build       archlinux:latest       bash -euo pipefail -c '
        pacman -Syu --noconfirm archiso
        ./scripts/build-iso.sh
      '
  fi
  echo "error: mkarchiso not found and docker is unavailable." >&2
  exit 1
fi

rm -rf "${WORK_DIR}"
mkdir -p "${WORK_DIR}" "${OUT_DIR}"

echo "Building DankOS Edition A ISO from ${PROFILE_DIR}..."
mkarchiso -v -w "${WORK_DIR}" -o "${OUT_DIR}" "${PROFILE_DIR}"

ISO_PATH="$(find "${OUT_DIR}" -maxdepth 1 -type f -name '*.iso' | head -n 1)"
if [[ -z "${ISO_PATH}" ]]; then
  echo "error: mkarchiso finished but no .iso was found in ${OUT_DIR}" >&2
  exit 1
fi

(
  cd "${OUT_DIR}"
  sha256sum "$(basename "${ISO_PATH}")" > "$(basename "${ISO_PATH}").sha256"
)

echo "Built ISO: ${ISO_PATH}"
cat "${ISO_PATH}.sha256"
