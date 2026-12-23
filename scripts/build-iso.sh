#!/usr/bin/env bash
# Builds the DankOS Edition A (Calamares + Limine + Btrfs) live ISO via mkarchiso.
# Runs natively inside an Arch Linux environment (e.g. GitHub Actions archlinux:latest
# container) or automatically delegates to Docker when invoked on a non-Arch host.
#
# When out/dankos-repo/dankos.db.tar.zst is present, automatically stages a temporary
# profile copy with the local [dankos] repository enabled and bakes those custom
# packages into the ISO without mutating git-tracked files.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE_DIR="${REPO_ROOT}/editions/calamares-iso/archiso-profile"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/work}"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out}"
LOCAL_REPO_DIR="${LOCAL_REPO_DIR:-${OUT_DIR}/dankos-repo}"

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

BUILD_PROFILE="${PROFILE_DIR}"
if [[ -f "${LOCAL_REPO_DIR}/dankos.db.tar.zst" ]]; then
  echo "Local DankOS repo detected at ${LOCAL_REPO_DIR} — enabling [dankos] in staged profile..."
  BUILD_PROFILE="${WORK_DIR}/staged-profile"
  cp -a "${PROFILE_DIR}" "${BUILD_PROFILE}"

  cat >> "${BUILD_PROFILE}/pacman.conf" <<EOF

[dankos]
SigLevel = Optional TrustAll
Server = file://${LOCAL_REPO_DIR}
EOF

  # Append every package name present in the local dankos repo database
  tar -tf "${LOCAL_REPO_DIR}/dankos.db.tar.zst"     | awk -F/ 'NF >= 2 && $2 == "desc" { print $1 }'     | sed -E 's/-[^-]+-[^-]+$//'     | LC_ALL=C sort -u >> "${BUILD_PROFILE}/packages.x86_64"
fi

echo "Building DankOS Edition A ISO from ${BUILD_PROFILE}..."
mkarchiso -v -w "${WORK_DIR}/archiso" -o "${OUT_DIR}" "${BUILD_PROFILE}"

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
