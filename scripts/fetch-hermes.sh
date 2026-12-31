#!/usr/bin/env bash
set -euo pipefail

HERMES_REPO="https://github.com/NousResearch/hermes-agent"
HERMES_COMMIT="d8778557d325ba4ad5c7da02ec9717c7e7b72e66"
HERMES_TAG="v1.1.2"

usage() {
  cat <<'EOF'
Usage: fetch-hermes.sh DEST_DIR

Fetch Hermes Agent at the pinned v1.1.2 commit and install it read-only
into DEST_DIR. DEST_DIR is typically AIROOTFS/opt/dankos/hermes.
EOF
}

case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  "") usage >&2; exit 1 ;;
esac

DEST="$1"
CACHE_DIR="${HERMES_CACHE_DIR:-$(mktemp -d)}"
mkdir -p "$CACHE_DIR"
SRC="$CACHE_DIR/hermes-agent"

if [[ ! -d "$SRC/.git" ]]; then
  git clone --filter=blob:none "$HERMES_REPO" "$SRC"
fi
git -C "$SRC" fetch --depth 1 origin "$HERMES_COMMIT"
git -C "$SRC" checkout --detach "$HERMES_COMMIT"
got="$(git -C "$SRC" rev-parse HEAD)"
if [[ "$got" != "$HERMES_COMMIT" ]]; then
  echo "error: Hermes checkout is $got, expected $HERMES_COMMIT ($HERMES_TAG)" >&2
  exit 1
fi

rm -rf "$DEST"
install -d -m 0755 "$DEST"
cp -a "$SRC/." "$DEST/"
rm -rf "$DEST/.git"
printf '%s\n' "$HERMES_COMMIT" > "$DEST/COMMIT"
printf '%s\n' "$HERMES_TAG" > "$DEST/VERSION"

install -d -m 0755 "$DEST/bin"
cat > "$DEST/bin/hermes" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)"
export HERMES_HOME="${HERMES_HOME:-$HOME/.hermes}"
export PYTHONNOUSERSITE=1
if [[ -x "$ROOT/.venv/bin/python" ]]; then
  exec "$ROOT/.venv/bin/python" -m hermes_cli.main "$@"
fi
exec python3 "$ROOT/hermes_cli/main.py" "$@"
EOF
chmod 0755 "$DEST/bin/hermes"
echo "Hermes $HERMES_TAG ($HERMES_COMMIT) staged at $DEST"
