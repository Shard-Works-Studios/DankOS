#!/usr/bin/env bash
set -euo pipefail

FREEFALL_VERSION="0.3.1"
FREEFALL_ASSET="Freefall-linux-x86_64.AppImage"
FREEFALL_SHA256="9d714061fb3cb787a58a54334ef540fcc6ecc954c8d513412edadee6ec584aa7"
FREEFALL_URL="https://github.com/walidboulanouar/freefall/releases/download/v${FREEFALL_VERSION}/${FREEFALL_ASSET}"

sq_offset() {
  local file="$1" size cand len
  size="$(stat -c %s "$file")"
  while read -r cand; do
    len="$(unsquashfs -s -o "$cand" "$file" 2>/dev/null | awk '/^Filesystem size/ { print $3 }')"
    [[ "$len" =~ ^[0-9]+$ ]] || continue
    if (( cand + len <= size )) && ! tail -c "$(( size - cand - len ))" "$file" | tr -d '\0' | grep -q .; then
      echo "$cand"
      return 0
    fi
  done < <(grep -abo hsqs "$file" | cut -d: -f1 | sort -rn)
  return 1
}

usage() {
  cat <<'EOF'
Usage: fetch-freefall.sh AIROOTFS_DIR

Download the pinned Freefall Linux release, verify its SHA256, and unpack it
into AIROOTFS_DIR/opt/dankos/freefall so the ISO ships Freefall without FUSE.
Set FREEFALL_CACHE_DIR to reuse a previously downloaded AppImage.
EOF
}

case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  "") usage >&2; exit 1 ;;
esac

AIROOTFS="$1"
[[ -d "$AIROOTFS" ]] || { echo "error: airootfs directory not found: $AIROOTFS" >&2; exit 1; }

CACHE_DIR="${FREEFALL_CACHE_DIR:-$(mktemp -d)}"
mkdir -p "$CACHE_DIR"
APPIMAGE="$CACHE_DIR/$FREEFALL_ASSET"

if [[ ! -f "$APPIMAGE" ]] || ! echo "$FREEFALL_SHA256  $APPIMAGE" | sha256sum -c --quiet - 2>/dev/null; then
  curl -fsSL --retry 3 --retry-delay 2 -o "$APPIMAGE.part" "$FREEFALL_URL"
  mv "$APPIMAGE.part" "$APPIMAGE"
fi
echo "$FREEFALL_SHA256  $APPIMAGE" | sha256sum -c -

command -v unsquashfs >/dev/null 2>&1 || { echo "error: unsquashfs (squashfs-tools) is required" >&2; exit 1; }

TARGET="$AIROOTFS/opt/dankos/freefall"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
OFFSET="$(sq_offset "$APPIMAGE")"
[[ "$OFFSET" =~ ^[0-9]+$ ]] || { echo "error: could not find the squashfs image inside $APPIMAGE" >&2; exit 1; }
unsquashfs -q -o "$OFFSET" -d "$WORK/freefall" "$APPIMAGE" >/dev/null

[[ -x "$WORK/freefall/AppRun" && -x "$WORK/freefall/usr/bin/freefall-linux" ]] || { echo "error: unexpected Freefall AppImage layout" >&2; exit 1; }
(cd "$WORK" && "$WORK/freefall/python/bin/python3" -I -c 'import freefall')

rm -rf "$TARGET"
install -d -m 0755 "$(dirname "$TARGET")"
cp -a "$WORK/freefall" "$TARGET"
printf '%s\n' "$FREEFALL_VERSION" > "$TARGET/VERSION"
printf '%s  %s\n' "$FREEFALL_SHA256" "$FREEFALL_ASSET" > "$TARGET/SHA256SUMS"

echo "Freefall $FREEFALL_VERSION staged at $TARGET ($(du -sh "$TARGET" | cut -f1) unpacked)"
