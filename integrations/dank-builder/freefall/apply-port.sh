#!/usr/bin/env bash
set -euo pipefail
ROOT="${1:-/opt/dankos/freefall}"
python3 - "$ROOT" <<'PY'
import pathlib, sys
root = pathlib.Path(sys.argv[1])
replacements = {
    root / "AppRun": [("127.0.0.1:8765", "127.0.0.1:8775"), ("8765", "8775")],
}
cli = next(root.glob("python/lib/python*/site-packages/freefall/cli.py"), None)
mcp = next(root.glob("python/lib/python*/site-packages/freefall/mcp/__init__.py"), None)
gate = next(root.glob("python/lib/python*/site-packages/freefall/safety/gate.py"), None)
for path in [root / "AppRun", cli, mcp]:
    if path is None or not path.exists():
        continue
    text = path.read_text()
    text = text.replace("8765", "8775")
    path.write_text(text)
if gate and gate.exists():
    text = gate.read_text()
    needle = "In dry-run nothing is injected"
    insert = '''
def dankbuilder_confirm(detail: str) -> bool:
    import os, socket
    path = os.environ.get("DANKBUILDER_CONFIRM_SOCK")
    if not path:
        return False
    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
        sock.connect(path)
        sock.sendall((detail + "\\n").encode())
        return sock.recv(16).startswith(b"allow")
    except OSError:
        return False
    finally:
        sock.close()

'''
    if "dankbuilder_confirm" not in text:
        gate.write_text(insert + text)
print("Freefall patched for port 8775")
PY
