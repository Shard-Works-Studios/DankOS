#!/usr/bin/env bash
# Builds the DankOS Build 2 (Cinnamon Edition) live ISO.
# 1. Assembles + verifies the Cinnamon archiso profile from the shared Edition A
#    base (scripts/build-cinnamon-profile.sh --check).
# 2. Hands that generated profile to the shared ISO builder (scripts/build-iso.sh),
#    which runs mkarchiso and packages the hybrid UEFI + BIOS Limine ISO.
# Requires shared-core-changes.patch (PROFILE_DIR override in build-iso.sh).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out}"
# Keep the generated profile outside WORK_DIR because build-iso.sh wipes WORK_DIR.
PROFILE_OUT="${CINNAMON_PROFILE_OUT:-${OUT_DIR}/cinnamon-profile}"

OUT_PROFILE="${PROFILE_OUT}" "${REPO_ROOT}/scripts/build-cinnamon-profile.sh" --check

export PROFILE_DIR="${PROFILE_OUT}"
export SKIP_KDE_PACKAGE_SYNC_CHECK=1
export EDITION_LABEL="Build 2 (Cinnamon Edition)"
exec "${REPO_ROOT}/scripts/build-iso.sh"
