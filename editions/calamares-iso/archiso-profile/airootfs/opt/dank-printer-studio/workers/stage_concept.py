import argparse
import gc
import os
import sys
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--prompt", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--model", default="playgroundai/playground-v2.5-1024px-aesthetic")
    parser.add_argument("--steps", type=int, default=24)
    parser.add_argument("--size", type=int, default=768)
    args = parser.parse_args()

    try:
        import imageio.v3 as iio
        import numpy as np
        import torch
        from diffusers import DiffusionPipeline
    except ImportError as exc:
        print(f"missing dependency: {exc}", file=sys.stderr)
        sys.exit(2)

    if not torch.cuda.is_available():
        print("CUDA GPU required for stage_concept", file=sys.stderr)
        sys.exit(3)

    models_dir = Path(os.environ.get("DANKPRINTER_MODELS_DIR", Path.home() / ".cache" / "dankprinter" / "models"))
    local_dir = models_dir / "concept2d"
    source = str(local_dir) if local_dir.exists() else args.model

    pipe = DiffusionPipeline.from_pretrained(source, torch_dtype=torch.float16, variant="fp16")
    pipe.enable_model_cpu_offload()
    pipe.enable_vae_slicing()

    prompt = f"{args.prompt}, full body character turnaround, clean neutral studio backdrop, crisp silhouette"
    result = pipe(prompt=prompt, num_inference_steps=args.steps, width=args.size, height=args.size)
    image = result.images[0]

    out_path = Path(args.output)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    iio.imwrite(out_path, np.asarray(image))

    del pipe
    gc.collect()
    torch.cuda.empty_cache()
    print(f"concept_written={out_path}")


if __name__ == "__main__":
    main()
