import argparse
import gc
import os
import subprocess
import sys
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--faces", type=int, default=60000)
    args = parser.parse_args()

    try:
        import torch
    except ImportError as exc:
        print(f"missing dependency: {exc}", file=sys.stderr)
        sys.exit(2)

    if not torch.cuda.is_available():
        print("CUDA GPU required for stage_triposg", file=sys.stderr)
        sys.exit(3)

    models_dir = Path(os.environ.get("DANKPRINTER_MODELS_DIR", Path.home() / ".cache" / "dankprinter" / "models"))
    repo_dir = models_dir / "triposg"
    entry = repo_dir / "scripts" / "inference_triposg.py"
    if not entry.exists():
        print(f"TripoSG repository not installed at {repo_dir}", file=sys.stderr)
        sys.exit(4)

    out_path = Path(args.output)
    out_path.parent.mkdir(parents=True, exist_ok=True)

    cmd = [
        sys.executable,
        str(entry),
        "--image-input",
        str(Path(args.input).resolve()),
        "--output-path",
        str(out_path.resolve()),
        "--faces",
        str(args.faces),
    ]
    proc = subprocess.run(cmd, cwd=str(repo_dir), check=False)
    gc.collect()
    torch.cuda.empty_cache()
    if proc.returncode != 0:
        sys.exit(proc.returncode)
    print(f"triposg_written={out_path}")


if __name__ == "__main__":
    main()
