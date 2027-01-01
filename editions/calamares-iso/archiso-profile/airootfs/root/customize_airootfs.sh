#!/usr/bin/env bash
set -euo pipefail
/usr/local/bin/dankos-pacman-keyring
install -Dm644 /usr/share/dankos/calamares/fstab/main.py /usr/lib/calamares/modules/fstab/main.py
