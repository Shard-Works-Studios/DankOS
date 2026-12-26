# DankPrinter Studio

Free, open-source 3D character and model workbench with a streamlined 5-step pipeline, live WebGL2 viewport, 88-joint humanoid skeleton rigging, real binary glTF 2.0 (`.glb`) export, and staged 12 GB VRAM CUDA workers for **TripoSG**, **Hunyuan3D-2.1**, and **UniRig**.

## Quick Start (Zero Dependencies)

```bash
cd /workspace/dank-printer-studio && node server.mjs
```

Open `http://127.0.0.1:4173` in Brave, or launch borderless desktop mode:

```bash
bash /workspace/dank-printer-studio/launch-desktop.sh
```

## 5-Step Pipeline

1. **Concept** — Prompt brief, 2D PNG/JPG dropzone, or instant Code Sculpt presets (`Anime Pilot`, `Chibi Hero`, `Relic Shrine`).
2. **Shape** — Switch between CPU Instant Engine, TripoSG (8 GB CUDA), or Hunyuan3D-2.1 (10 GB CUDA), plus live proportion controls.
3. **Paint** — Four surface palettes (`Pilot`, `Ember`, `Frost`, `Jade`), two-tone cel shading toggle, and low-VRAM 512 px Hunyuan3D PBR painting.
4. **Rig 88** — Full 88-joint skeleton (root, pelvis, 4 spine, neck/head/jaw/eyes/brows, clavicles, limb twist bones, 30 finger joints, legs/feet/toes, 8 hair joints, 10 coat joints) with 6 pose presets, live X/Y/Z joint manipulation, and 3D bone overlay.
5. **Export** — 1-click binary `.glb` export with `POSITION`, `NORMAL`, `COLOR_0`, and optional 88-joint `JOINTS_0` / `WEIGHTS_0` skinning for **Godot 4**, **Spawn**, and **Blender**.

## Optional 12 GB CUDA Workers (RTX 3060 Linux)

Each Python worker runs in its own isolated subprocess and exits immediately after writing its artifact, freeing 100% of GPU VRAM between stages:

```bash
bash /workspace/dank-printer-studio/install-gpu-workers.sh
```

## License

MIT License (see `LICENSE`). Includes plain-JavaScript procedural sculpting math adapted from `andrewtdiz/anime-pilot` under MIT.
