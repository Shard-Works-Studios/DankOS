#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PORT="${PORT:-4173}"
URL="http://127.0.0.1:${PORT}"

node "$ROOT_DIR/server.mjs" &
SERVER_PID=$!

trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT

for _ in $(seq 1 30); do
  if curl -fsS "$URL/api/status" >/dev/null 2>&1; then
    break
  fi
  sleep 0.2
done

if command -v brave >/dev/null 2>&1; then
  brave --app="$URL" --window-size=1440,900
elif command -v brave-browser >/dev/null 2>&1; then
  brave-browser --app="$URL" --window-size=1440,900
elif command -v google-chrome >/dev/null 2>&1; then
  google-chrome --app="$URL" --window-size=1440,900
elif command -v chromium >/dev/null 2>&1; then
  chromium --app="$URL" --window-size=1440,900
else
  echo "Open $URL in Brave"
  wait "$SERVER_PID"
fi
