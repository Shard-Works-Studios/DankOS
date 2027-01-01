#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
UNIT="${ROOT}/editions/calamares-iso/archiso-profile/airootfs/usr/lib/systemd/user/dankos-grokbot.service"
ENABLE="${ROOT}/editions/calamares-iso/archiso-profile/airootfs/usr/local/bin/dankos-grokbot-enable"
UPDATE="${ROOT}/editions/calamares-iso/archiso-profile/airootfs/usr/local/bin/dankos-update"
IMM_UPDATE="${ROOT}/editions/immutable/overlay/airootfs/usr/local/bin/dankos-immutable-update"
WANTS="${ROOT}/editions/calamares-iso/archiso-profile/airootfs/etc/systemd/user/graphical-session.target.wants/dankos-grokbot.service"

fail() {
  echo "error: $1" >&2
  exit 1
}

[[ -f "$UNIT" ]] || fail "missing dankos-grokbot.service"
grep -qx 'WantedBy=graphical-session.target' "$UNIT" || fail "WantedBy=graphical-session.target is required"
grep -qx 'Restart=always' "$UNIT" || fail "Restart=always is required"
grep -qx 'RestartSec=5' "$UNIT" || fail "RestartSec=5 is required"
grep -qx 'StartLimitIntervalSec=60' "$UNIT" || fail "StartLimitIntervalSec is required"
grep -qx 'StartLimitBurst=5' "$UNIT" || fail "StartLimitBurst is required"
grep -qx 'CPUWeight=50' "$UNIT" || fail "CPUWeight must be lowered"
grep -qx 'MemoryHigh=2G' "$UNIT" || fail "MemoryHigh must be set"
grep -qx 'ExecStart=/usr/local/bin/grok-bot' "$UNIT" || fail "ExecStart must use the ISO grok-bot launcher"
grep -q 'Documentation=https://wiki.archlinux.org/title/Systemd/User' "$UNIT" || fail "missing Arch systemd user credit"
[[ -x "$ENABLE" ]] || fail "dankos-grokbot-enable must be executable"
[[ -L "$WANTS" ]] || fail "graphical-session wants symlink missing"
[[ "$(readlink "$WANTS")" == "../../../../usr/lib/systemd/user/dankos-grokbot.service" ]] || fail "wants symlink must be relative"

if find "${ROOT}/editions" -path '*/autostart/*' -iname '*grok*' | grep -q .; then
  fail "Grok Bot XDG autostart entry must not ship"
fi

grep -q 'enable_grokbot' "${ROOT}/tools/dankos-update/src/regular.rs" || fail "dankos-update must enable Grok Bot on existing machines"
grep -q 'enable_grokbot' "${ROOT}/tools/dankos-update/src/immutable.rs" || fail "dankos-immutable-update must enable Grok Bot on existing machines"
grep -q 'dankos-grokbot-enable' "${ROOT}/tools/dankos-update/src/sys.rs" || fail "dankos-update must call dankos-grokbot-enable"
"$ENABLE" --dry-run | grep -qx 'exec=/usr/local/bin/grok-bot'
if [[ -n "${DANKOS_UPDATE_BIN:-}" && -x "${DANKOS_UPDATE_BIN}" ]]; then
  "$UPDATE" --dry-run | grep -q 'dankos-grokbot-enable'
  "$IMM_UPDATE" --dry-run | grep -q 'dankos-grokbot-enable'
fi

tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT
mkdir -p "$tmpdir/home/.config/autostart"
printf '%s\n' '[Desktop Entry]' 'Name=Grok Bot' 'Exec=/usr/local/bin/grok-bot' > "$tmpdir/home/.config/autostart/grok-bot.desktop"
HOME="$tmpdir/home" "$ENABLE" --strip-autostart
[[ ! -e "$tmpdir/home/.config/autostart/grok-bot.desktop" ]] || fail "duplicate autostart entry was not removed"

echo "OK: dankos-grokbot.service"
