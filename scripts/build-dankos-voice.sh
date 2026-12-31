#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VOICE_DIR="${ROOT}/tools/dankos-voice"
PROFILE="${1:-release}"

export GGML_NATIVE=OFF
export GGML_AVX512=OFF
export GGML_AVX512_VBMI=OFF
export GGML_AVX512_VNNI=OFF
export GGML_AVX512_BF16=OFF
export RUSTFLAGS="${RUSTFLAGS:+${RUSTFLAGS} }-C target-cpu=x86-64-v2"

if [[ "${PROFILE}" == "release" ]]; then
  cargo build --release --locked --manifest-path "${VOICE_DIR}/Cargo.toml"
else
  cargo build --locked --manifest-path "${VOICE_DIR}/Cargo.toml"
fi
