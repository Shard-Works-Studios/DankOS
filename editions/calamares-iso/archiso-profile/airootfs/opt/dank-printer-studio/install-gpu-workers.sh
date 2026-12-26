#!/usr/bin/env bash
set -euo pipefail

CACHE_ROOT="${DANKPRINTER_CACHE_DIR:-$HOME/.cache/dankprinter}"
VENV_DIR="$CACHE_ROOT/venv"
MODELS_DIR="${DANKPRINTER_MODELS_DIR:-$CACHE_ROOT/models}"

mkdir -p "$MODELS_DIR"

python3 -m venv "$VENV_DIR"
source "$VENV_DIR/bin/activate"

pip install --upgrade pip
pip install torch torchvision torchaudio --index-url https://download.pytorch.org/whl/cu124
pip install diffusers transformers accelerate safetensors trimesh imageio numpy huggingface_hub

if [ ! -d "$MODELS_DIR/triposg" ]; then
  git clone --depth 1 https://github.com/VAST-AI-Research/TripoSG.git "$MODELS_DIR/triposg"
fi

if [ ! -d "$MODELS_DIR/hunyuan3d" ]; then
  git clone --depth 1 https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1.git "$MODELS_DIR/hunyuan3d"
fi

if [ ! -d "$MODELS_DIR/unirig" ]; then
  git clone --depth 1 https://github.com/VAST-AI-Research/UniRig.git "$MODELS_DIR/unirig"
fi

echo "DankPrinter Studio GPU workers prepared in $CACHE_ROOT"
echo "Activate with: source $VENV_DIR/bin/activate"
