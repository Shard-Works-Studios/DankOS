import argparse
import gc
import os
import subprocess
import sys
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--mesh", required=True)
    parser.add_argument("--image", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--resolution", type=int, default=512)
    args = parser.parse_args()

    try:
        import torch
    except ImportError as exc:
        print(f"missing dependency: {exc}", file=sys.stderr)
        sys.exit(2)

    if not torch.cuda.is_available():
        print("CUDA GPU required for stage_hunyuan_pbr", file=sys.stderr)
        sys.exit(3)

    models_dir = Path(os.environ.get("DANKPRINTER_MODELS_DIR", Path.home() / ".cache" / "dankprinter" / "models"))
    repo_dir = models_dir / "hunyuan3d"
    entry = repo_dir / "hy3dpaint" / "textureGenPipeline.py"
    if not entry.exists():
        print(f"Hunyuan3D-2.1 repository not installed at {repo_dir}", file=sys.stderr)
        sys.exit(4)

    out_path = Path(args.output)
    out_path.parent.mkdir(parents=True, exist_ok=True)

    env = dict(os.environ)
    env["PYTORCH_CUDA_ALLOC_CONF"] = "expandable_segments:True"
    cmd = [
        sys.executable,
        str(entry),
        "--mesh_path",
        str(Path(args.mesh).resolve()),
        "--image_path",
        str(Path(args.image).resolve()),
        "--output_mesh_path",
        str(out_path.resolve()),
        "--max_num_view",
        "6",
        "--resolution",
        str(args.resolution),
    ]
    proc = subprocess.run(cmd, cwd=str(repo_dir), env=env, check=False)
    gc.collect()
    torch.cuda.empty_cache()
    if proc.returncode != 0:
        sys.exit(proc.returncode)
    print(f"hunyuan_pbr_written={out_path}")


if __name__ == "__main__":
    main()
