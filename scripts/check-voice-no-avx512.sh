#!/usr/bin/env bash
set -euo pipefail

BIN="${1:-}"
if [[ -z "${BIN}" || ! -f "${BIN}" ]]; then
  echo "usage: check-voice-no-avx512.sh <dankos-voice binary>" >&2
  exit 2
fi

if ! command -v objdump >/dev/null 2>&1; then
  echo "error: objdump is required to check for AVX-512 instructions" >&2
  exit 1
fi

matches="$(objdump -d "${BIN}" | grep -Ei 'zmm|evex' || true)"
if [[ -n "${matches}" ]]; then
  echo "error: ${BIN} contains AVX-512 instructions" >&2
  printf '%s\n' "${matches}" | head -20 >&2
  exit 1
fi

echo "OK: ${BIN} has zero AVX-512 instructions"
