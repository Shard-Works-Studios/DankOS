#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/out}"
STAGE="${OUT_DIR}/dankos-update-bundle"
TARBALL="${OUT_DIR}/dankos-update-x86_64.tar.gz"
UPDATE_DIR="${REPO_ROOT}/tools/dankos-update"
BASE="${REPO_ROOT}/editions/calamares-iso/archiso-profile/airootfs"
IMM="${REPO_ROOT}/editions/immutable/overlay/airootfs"

mkdir -p "${OUT_DIR}"
rm -rf "${STAGE}"
mkdir -p "${STAGE}"

if command -v cargo >/dev/null 2>&1; then
  cargo build --release --locked --manifest-path "${UPDATE_DIR}/Cargo.toml"
  BIN="${UPDATE_DIR}/target/release/dankos-update"
else
  echo "error: cargo is required to build the dankos-update bundle" >&2
  exit 1
fi

install -Dm755 "${BIN}" "${STAGE}/usr/lib/dankos/dankos-update"
install -Dm755 "${BASE}/usr/local/bin/dankos-update" "${STAGE}/usr/local/bin/dankos-update"
install -Dm755 "${IMM}/usr/local/bin/dankos-immutable-update" "${STAGE}/usr/local/bin/dankos-immutable-update"
install -Dm644 "${BASE}/etc/dankos/update.conf" "${STAGE}/etc/dankos/update.conf"
install -Dm644 "${BASE}/etc/systemd/user/dankos-update-check.service" "${STAGE}/etc/systemd/user/dankos-update-check.service"
install -Dm644 "${BASE}/etc/systemd/user/dankos-update-check.timer" "${STAGE}/etc/systemd/user/dankos-update-check.timer"
install -Dm644 "${IMM}/etc/systemd/user/dankos-immutable-update-check.service" "${STAGE}/etc/systemd/user/dankos-immutable-update-check.service"
install -Dm644 "${IMM}/etc/systemd/user/dankos-immutable-update-check.timer" "${STAGE}/etc/systemd/user/dankos-immutable-update-check.timer"
install -Dm644 "${BASE}/usr/lib/systemd/user-preset/90-dankos-update.preset" "${STAGE}/usr/lib/systemd/user-preset/90-dankos-update.preset"
install -Dm644 "${IMM}/usr/lib/systemd/user-preset/90-dankos-immutable-update.preset" "${STAGE}/usr/lib/systemd/user-preset/90-dankos-immutable-update.preset"
install -Dm644 "${BASE}/usr/share/applications/dankos-update.desktop" "${STAGE}/usr/share/applications/dankos-update.desktop"
install -Dm644 "${BASE}/usr/share/applications/dankos-update-rollback.desktop" "${STAGE}/usr/share/applications/dankos-update-rollback.desktop"
install -Dm644 "${IMM}/usr/share/applications/dankos-immutable-update.desktop" "${STAGE}/usr/share/applications/dankos-immutable-update.desktop"
install -Dm644 "${IMM}/usr/share/applications/dankos-immutable-update-rollback.desktop" "${STAGE}/usr/share/applications/dankos-immutable-update-rollback.desktop"
install -Dm644 "${BASE}/etc/xdg/autostart/dankos-update-tray.desktop" "${STAGE}/etc/xdg/autostart/dankos-update-tray.desktop"
install -Dm644 "${IMM}/etc/xdg/autostart/dankos-update-tray.desktop" "${STAGE}/etc/xdg/autostart/dankos-immutable-update-tray.desktop"

cat > "${STAGE}/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

if [[ "$(id -u)" -ne 0 ]]; then
  echo "error: run sudo ./install.sh" >&2
  exit 1
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
install -Dm755 "${ROOT}/usr/lib/dankos/dankos-update" /usr/lib/dankos/dankos-update
install -Dm755 "${ROOT}/usr/local/bin/dankos-update" /usr/local/bin/dankos-update
install -Dm755 "${ROOT}/usr/local/bin/dankos-immutable-update" /usr/local/bin/dankos-immutable-update
install -Dm644 "${ROOT}/etc/dankos/update.conf" /etc/dankos/update.conf
install -Dm644 "${ROOT}/etc/systemd/user/dankos-update-check.service" /etc/systemd/user/dankos-update-check.service
install -Dm644 "${ROOT}/etc/systemd/user/dankos-update-check.timer" /etc/systemd/user/dankos-update-check.timer
install -Dm644 "${ROOT}/etc/systemd/user/dankos-immutable-update-check.service" /etc/systemd/user/dankos-immutable-update-check.service
install -Dm644 "${ROOT}/etc/systemd/user/dankos-immutable-update-check.timer" /etc/systemd/user/dankos-immutable-update-check.timer
install -Dm644 "${ROOT}/usr/lib/systemd/user-preset/90-dankos-update.preset" /usr/lib/systemd/user-preset/90-dankos-update.preset
install -Dm644 "${ROOT}/usr/lib/systemd/user-preset/90-dankos-immutable-update.preset" /usr/lib/systemd/user-preset/90-dankos-immutable-update.preset
install -Dm644 "${ROOT}/usr/share/applications/dankos-update.desktop" /usr/share/applications/dankos-update.desktop
install -Dm644 "${ROOT}/usr/share/applications/dankos-update-rollback.desktop" /usr/share/applications/dankos-update-rollback.desktop
install -Dm644 "${ROOT}/usr/share/applications/dankos-immutable-update.desktop" /usr/share/applications/dankos-immutable-update.desktop
install -Dm644 "${ROOT}/usr/share/applications/dankos-immutable-update-rollback.desktop" /usr/share/applications/dankos-immutable-update-rollback.desktop
install -d -m 0755 /etc/xdg/autostart

install -d -m 0755 /etc/systemd/user/timers.target.wants
edition="regular"
if [[ -f /etc/dankos/immutable.conf ]] && grep -Eq '^DANKOS_EDITION="?immutable"?$' /etc/dankos/immutable.conf; then
  edition="immutable"
elif grep -qx 'VARIANT_ID=immutable' /etc/os-release 2>/dev/null; then
  edition="immutable"
fi

if [[ "${edition}" == "immutable" ]]; then
  rm -f /etc/systemd/user/timers.target.wants/dankos-update-check.timer
  ln -sfn ../dankos-immutable-update-check.timer /etc/systemd/user/timers.target.wants/dankos-immutable-update-check.timer
  rm -f /usr/share/applications/dankos-update.desktop
  rm -f /usr/share/applications/dankos-update-rollback.desktop
  install -Dm644 "${ROOT}/etc/xdg/autostart/dankos-immutable-update-tray.desktop" /etc/xdg/autostart/dankos-update-tray.desktop
else
  rm -f /etc/systemd/user/timers.target.wants/dankos-immutable-update-check.timer
  ln -sfn ../dankos-update-check.timer /etc/systemd/user/timers.target.wants/dankos-update-check.timer
  rm -f /usr/share/applications/dankos-immutable-update.desktop
  rm -f /usr/share/applications/dankos-immutable-update-rollback.desktop
  install -Dm644 "${ROOT}/etc/xdg/autostart/dankos-update-tray.desktop" /etc/xdg/autostart/dankos-update-tray.desktop
fi

if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload || true
  if [[ -n "${SUDO_USER:-}" && "${SUDO_USER}" != "root" ]]; then
    uid="$(id -u "${SUDO_USER}")"
    if [[ "${edition}" == "immutable" ]]; then
      systemctl --user --machine="${SUDO_USER}@" daemon-reload || true
      systemctl --user --machine="${SUDO_USER}@" enable --now dankos-immutable-update-check.timer || true
    else
      systemctl --user --machine="${SUDO_USER}@" daemon-reload || true
      systemctl --user --machine="${SUDO_USER}@" enable --now dankos-update-check.timer || true
    fi
    unset uid
  fi
fi

echo "DankOS updater installed for the ${edition} edition."
echo "The check timer is enabled. Updates apply only after you choose Update now."
EOF
chmod 0755 "${STAGE}/install.sh"

tar -C "${STAGE}" -czf "${TARBALL}" .
echo "Built ${TARBALL}"
