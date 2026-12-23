# Edition B — Immutable Atomic Edition (Arkdep + Limine)

Immutable Arch-based OS using **Arkdep** (`arkanelinux/arkdep`) with **Limine** (via a clean Arkdep post-deploy hook that writes Limine entries for each deployment) and read-only Btrfs subvolume deployments.

## Image Streams
- `dank-os-nvidia` — Pre-baked for NVIDIA Turing+ GPUs (RTX 3060) with `nvidia-open` and `linux-cachyos`.
- `dank-os-amd` — Pre-baked for AMD GPUs & Steam Deck with `mesa` / `vulkan-radeon` and `linux-cachyos-deckify`.

## Why Separate Images + Limine?
- Baking GPU drivers into separate signed images eliminates runtime DKMS compilation on immutable roots and guarantees clean, instant rollbacks.
- Using **Limine** across both Edition A and Edition B gives the whole OS one unified, clean, customizable boot screen.
