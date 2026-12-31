#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${REPO_ROOT}/editions/calamares-iso/archiso-profile/packages.x86_64"

SOURCES=(
  "${REPO_ROOT}/packages/base.txt"
  "${REPO_ROOT}/packages/desktop-kde-omarchy.txt"
  "${REPO_ROOT}/packages/gaming-mode.txt"
  "${REPO_ROOT}/packages/gaming-next.txt"
  "${REPO_ROOT}/packages/performance.txt"
  "${REPO_ROOT}/packages/vm-overlay.txt"
  "${REPO_ROOT}/packages/dankbot.txt"
  "${REPO_ROOT}/editions/calamares-iso/packages-live.txt"
)

for src in "${SOURCES[@]}"; do
  if [[ ! -f "${src}" ]]; then
    echo "error: missing manifest ${src}" >&2
    exit 1
  fi
done

TMP_FILE="$(mktemp)"
trap 'rm -f "${TMP_FILE}"' EXIT

cat "${SOURCES[@]}" | sed 's/#.*//' | tr -d '\r' | awk 'NF { print $1 }' | LC_ALL=C sort -u > "${TMP_FILE}"

if [[ "${1:-}" == "--check" ]]; then
  manifests_match() {
    local current expected
    current="$(cat "${TARGET}"; printf x)"
    expected="$(cat "${TMP_FILE}"; printf x)"
    [[ "${current}" == "${expected}" ]]
  }
  if [[ ! -f "${TARGET}" ]] || ! manifests_match; then
    echo "error: ${TARGET} is out of sync. Run ./scripts/sync-iso-packages.sh" >&2
    exit 1
  fi
  echo "OK: packages.x86_64 is in sync with shared manifests."
else
  mv "${TMP_FILE}" "${TARGET}"
  echo "Updated ${TARGET} ($(grep -vc '^#' "${TARGET}") packages)."
fi
