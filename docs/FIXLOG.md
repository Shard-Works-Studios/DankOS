# DankOS Fix Log

Every fix: what broke, why, how it was fixed, where, and how it was proven.

## 2027-01-01: CI keybinds step died on an unclosed quote
- Symptom: CI Validation run 53200190790 passed the updater AVX-512 check, then `Run dankos-keybinds format, lint, tests, and shortcut emit check` failed with `line 12: unexpected EOF while looking for matching `''` after all 11 tests passed.
- Cause: stacking PR #8 left the last keybinds check truncated as `! grep -E '^[^#]*Meta`. The original line from `3c09ebf` was `! grep -E '^[^#]*Meta$' ../../editions/calamares-iso/archiso-profile/airootfs/etc/xdg/kglobalshortcutsrc`. The unclosed quote made bash fail before that check ran. Earlier CI on this PR never reached the step.
- Fix: restore the original quoted grep and path. A later dry-run of the remaining steps also found two checks that would fail next: the first shell step still required `OLLAMA_KEEP_ALIVE=0` after Dank Builder changed the unit to `30s`, and `grep -q 'SigLevel = Required'` only matched the removed `[dankos]` line because the global `SigLevel` line uses aligned spaces. Those checks now expect `OLLAMA_KEEP_ALIVE=30s` and `^SigLevel[[:space:]]*=[[:space:]]*Required`.
- Verification: extracted each remaining CI `run` block, `bash -n` succeeded, and the blocks ran locally with the same commands CI uses.

## 2027-01-01: dankos-update release binary contained AVX-512 instructions
- Symptom: CI Validation failed with `error: dankos-update contains AVX-512 instructions` after the updater format, lint, and tests passed. The release build had 61 matches for `zmm` or `evex`.
- Cause: `objdump` showed every match in `crc32fast` 1.5.6, in `calculate_avx512` and `get512`. Iced pulls that crate in through `png` and `flate2`. On rustc 1.89 and newer, `crc32fast` sets the `stable_vpclmulqdq` cfg and compiles a runtime-dispatched AVX-512 CRC kernel. The crate documents only the `std` and `nightly` features, and neither one turns that kernel off. The AVX-512 objdump step was already on `stacked/all-6-20261231`. This PR did not add it, and it did not change `crc32fast`. Earlier CI on this PR stopped at `cargo fmt --check` in the same step, so the release build never ran. After formatting passed, the existing check ran and failed. `dankos-voice` already avoids this by patching the same crate so `build.rs` leaves `stable_vpclmulqdq` unset.
- Fix: `tools/dankos-update` now patches `crc32fast` to `tools/dankos-voice/vendor/crc32fast`. That copy keeps the SSE CRC path and does not compile the wide VPCLMUL kernels. The CI objdump check is unchanged.
- Verification: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` pass for `tools/dankos-update`. A release build with `RUSTFLAGS="-C target-cpu=x86-64-v2"` has zero `zmm` or `evex` matches.

## 2027-01-01: dank-builder was not rustfmt-clean
- Symptom: after the updater step, CI would fail `cargo fmt --check` in `tools/dank-builder`.
- Cause: `src/mcp.rs`, `src/bin/dank-builder-mcp.rs`, and `tests/offbrand_mcp.rs` were already unformatted on `stacked/all-6-20261231`.
- Fix: ran `cargo fmt` in `tools/dank-builder`. Formatting only.
- Verification: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` pass for `tools/dank-builder`.

## 2027-01-01: CI stopped at dankos-update, and bare --dry-run opened the GUI
- Symptom: CI Validation failed `cargo fmt --check` in `tools/dankos-update`. After that, later checks would also fail: `dankos-update --dry-run` opened the updater window, and `scripts/test-grokbot-service.sh` required the thin updater wrappers to mention `dankos-grokbot-enable`.
- Cause: `boot.rs`, `immutable.rs`, and `migrate.rs` were unformatted on the base branch. The Rust CLI treated a bare `--dry-run` as GUI mode. The wrappers only exec the binary, and the binary never enabled Grok Bot.
- Fix: ran `cargo fmt`. A bare `--dry-run` now runs the apply dry-run. Regular updates, Immutable updates, and migration call `dankos-grokbot-enable` when that helper is installed. The Grok Bot service test checks those updater sources and the dry-run output.
- Verification: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` pass for `tools/dankos-update`. Both edition dry-runs print the Grok Bot enable step, and `scripts/test-grokbot-service.sh` passes.

## 2027-01-01: dankos-update was not rustfmt-clean
- Symptom: CI Validation failed at `cargo fmt --check` in `tools/dankos-update`, and the later Game Mode, package, and shell checks were skipped.
- Cause: `boot.rs`, `immutable.rs`, and `migrate.rs` were already unformatted on `stacked/all-6-20261231`.
- Fix: ran `cargo fmt` in `tools/dankos-update`. Formatting only.
- Verification: `cargo fmt --check` passes with rustfmt 1.12.0.

## 2027-01-01: polkit prompts failed because /etc/pam.d/polkit-1 was missing
- Symptom: on a real v2027.01.01.1 install, every pkexec/polkit prompt failed with "Not authorized" even with the right password. The KDE agent logged "Finish obtain authorization: false". The user was in wheel, and sudo worked. Restoring `/etc/pam.d/polkit-1` from `/usr/lib/pam.d/polkit-1` fixed it.
- Cause: no DankOS build, cleanup, customize, or Immutable overlay step deletes or shadows that file. The published Immutable ISO has `/usr/lib/pam.d/polkit-1` from polkit 128-2 and no `/etc/pam.d/polkit-1`. `/etc/pam.d/other` denies unknown services. The installed machine did not successfully authenticate from the vendor file alone, so the missing `/etc` copy made every prompt fail.
- Fix: `dankos-restore-pam` copies each `/usr/lib/pam.d` file into `/etc/pam.d` only when the `/etc` name is absent, then requires a usable `polkit-1` file. `customize_airootfs.sh` runs it after packages are installed, and `dankos-cleanup-live` runs it again on install. `scripts/build-iso.sh` fails if the built airootfs lacks `/etc/pam.d/polkit-1`. Profile and CI checks fail if the restore step is missing, if the profile ships a masking `/etc/pam.d/polkit-1`, or if `etc/sddm.conf.d` contains `User=root`.
- Verification: unpacked the v2027.01.01.1 Immutable squashfs and confirmed the missing `/etc` file and the vendor file. `bash -n` and `shellcheck` on the restore script. A rebuilt ISO install was not run here.

## 2027-01-01: Grok Bot launcher failed when clicked several times at once
- Symptom: clicking the Grok Bot launcher several times in parallel produced a download error.
- Cause: concurrent runs wrote the same `.part` file and raced the install.
- Fix: apply the tested launcher patch. The installer takes an exclusive `flock` on `~/.cache/grok-bot/install.lock`, downloads to a unique `mktemp` `.part`, atomically `mv`s it into place, and removes the partial file on exit. `util-linux`, which provides `flock`, is now listed in `packages/base.txt` for both editions.
- Verification: Matt's desktop already ran two parallel installs; both exited 0 and downloaded only once. `shellcheck` on `grok-bot`.

## 2027-01-01: Installed KDE systems had no volume tray or Sound settings
- Symptom: on a real DankOS v2027.01.01.1 install, `pacman -Q plasma-pa` reported not found. There was no tray volume icon and no Sound settings module.
- Cause: the minimal KDE package list shipped `plasma-desktop` and PipeWire, but omitted `plasma-pa` and `pavucontrol`.
- Fix: add `plasma-pa` and `pavucontrol` to `packages/desktop-kde-omarchy.txt`, regenerate `editions/calamares-iso/archiso-profile/packages.x86_64`, and require both packages in the Immutable profile check. Cinnamon already listed `pavucontrol`.
- Verification: `scripts/sync-iso-packages.sh --check` and `scripts/build-immutable-profile.sh --check` pass, and both package names are in the Regular and Immutable lists. A rebuilt ISO install was not run here.

## 2027-01-01: Installed systems had empty pacman sync databases and a missing dankos.db
- Symptom: after install, the first pacman query warned that the core, extra, multilib, and dankos sync databases did not exist.
- Cause: `mkarchiso` deletes `/var/lib/pacman/sync` in `_cleanup_pacstrap_dir()` before writing `airootfs.sfs`. Calamares unpacks that live tree, so the installed system inherits the empty sync directory. Separately, `airootfs/etc/pacman.conf` enabled `[dankos]` at GitHub release and Pages URLs that do not publish `dankos.db`, so every `pacman -Sy` failed on that repo.
- Fix: after `mkarchiso`, copy the build host's `core.db`, `extra.db`, and `multilib.db` back into the airootfs and rebuild the squashfs. That leaves the databases in the live ISO, and Calamares copies them into the target, including the `/@var` subvolume. Do not run a first-boot `pacman -Sy`. Drop `[dankos]` from the default installed `pacman.conf` until a signed `dankos.db` is published. The ISO build still enables a local `file://` `[dankos]` repo in the mkarchiso profile `pacman.conf`. `dankos-cleanup-live` also strips a leftover `[dankos]` section. The updater still adds the signed repo through its own temporary pacman config when it is ready.
- Verification: `bash -n` and `shellcheck` on `scripts/build-iso.sh` and `dankos-cleanup-live`; CI now asserts the installed `pacman.conf` has no `[dankos]` section. The squashfs rebuild was not executed here because ISO builds were out of scope.

## 2027-01-01: Desktop default audio sink preferred analog over HDMI
- Symptom: on the same install, the default sink was the motherboard analog output instead of the HDMI/DisplayPort monitor.
- Cause: WirePlumber ranks the default sink by `priority.session`. On many HDA cards the analog node outranks HDMI/DP, so a connected monitor with audio is not selected.
- Fix: `dankos-audio-priority.service` writes `/etc/wireplumber/wireplumber.conf.d/51-dankos-hdmi-priority.conf` on desktop chassis types and raises HDMI/DP `priority.session` to 2000. Portable chassis types 8, 9, 10, 11, 14, 30, 31, and 32, and machines with no chassis type, keep the stock priorities so laptop speakers stay the default. Analog is never disabled. A saved user default still outranks these priorities.
- Verification: `bash -n` and `shellcheck` on `dankos-audio-priority`. Real-machine `wpctl status` before and after the drop-in was not re-run here.

## 2027-01-01: Game Mode wrote SDDM autologin as root
- Symptom: on a real machine on Jan 1, 2027, Game Mode wrote `/etc/sddm.conf.d/zz-dankos-next-session.conf` with `User=root`, `Session=dankos-gamemode`, `Relogin=true`. SDDM auto-logged root into a failing gamescope session, left a dead TTY, and after reboot the login screen offered only root.
- Cause: `elevate_apply_session()` re-ran `apply-session` through pkexec/sudo. As root, `write_next_session()` used `current_user()`, which read `$USER`/`$LOGNAME`. Those are `root` under pkexec. The shell wrappers `dankos-gaming-mode`, `dankos-gamemode-session`, `dankos-return-to-desktop`, and `os-session-select` only exec the Rust binary, so they inherited the same bug. `Relogin=true` then retried the broken session.
- Fix: the unprivileged side passes its uid in `apply-session`. The privileged side checks that uid against `PKEXEC_UID`/`SUDO_UID`, otherwise resolves `PKEXEC_UID`, then `SUDO_UID`/`SUDO_USER`, then `$USER`/`$LOGNAME` via `/etc/passwd`. Autologin for root or any uid below 1000 is refused and logged. Session start still clears the drop-in. Return and a failed Game Mode session write the desktop session for the real user, or clear the file if that write fails. Missing Steam or gamescope falls back to the desktop session. `Relogin=true` stays so logout can enter the next session; the session start clear stops a crash loop (`539f599`).
- Verification: `cargo test --locked` and `cargo clippy --all-targets -- -D warnings` in `tools/dankos-gamemode` (17 tests, including PKEXEC_UID resolution, SUDO_USER fallback, refusing root, and the written file containing the real user). Real-machine pkexec Game Mode switch was not re-run here.

## 2027-01-01: Immutable installer name `n` was not in git; fresh boot stays rw `/@`
- Symptom: report that Calamares ran `/usr/local/bin/n`, that `dankos-install-immutable` usage said `Usage: n`, and that `scripts/build-immutable-profile.sh` plus `immutable.conf` used the truncated name.
- Cause: `git log -S 'bin/n'`, `git log -S 'Usage: n'`, GitHub code search, `main`, `stacked/all-6-20261231` (`0933925` / `v2027.01.01.1`), and every commit that touched those files all still name `dankos-install-immutable`. The truncation is not in this repository history. A missing `/usr/local/bin/n` would fail the Calamares shellprocess step, because `shellprocess-immutable.conf` does not set `ignoreFailure`.
- Fix: no rename was required on this branch. Added `--check` assertions that Calamares, usage text, `immutable.conf`, and the assembled profile keep `dankos-install-immutable`, that no `airootfs/usr/local/bin/n` exists, and that a fresh Limine dry-run with `dankos-initial` present and no active file defaults to `rootflags=subvol=/@ rw`. The read-only `dankos-initial` snapshot stays a rollback entry. PR #2 (`cursor/immutable-ro-boot-7351`) is not in this stack; that PR would make the read-only deployment the default and must not land as-is if the default boot must stay the rw `/@` root (`539f599`).
- Verification: `bash -n` and `shellcheck` on the touched scripts; `scripts/build-immutable-profile.sh --check` passed, including the new installer-name and rw `/@` checks. The assembled profile has `dankos-install-immutable` and no file named `n`. The published v2027.01.01.1 ISO squashfs was not unpacked here. A real Calamares Immutable install was not re-run here.

## 2026-12-31: Push-to-talk hold reverted to 4 seconds
- Symptom: PR #4 shipped a 4000 ms hold and a "keep holding…" cue.
- Cause: the run followed an older instruction; Matt's final call at 1:47 PM CT was "the 0.4 second press is fine."
- Fix: default `hold_ms = 400` in code, shipped configs, docs and Welcome; cue removed (`9f2192c`, branch `cursor/hold-super-ptt-a49b`).
- Proof: `config::tests::parses_example_config` asserts 400; CI green.

## 2026-12-31: Updater Rollback button failed; undo-migration failed; bad-boot fallback did nothing
- Symptom: full VM test had `dankos-update --rollback` fail twice, `--rollback-migration` fail, boot guard never recovered.
- Cause: the `/usr/local/bin/dankos-update` wrapper forced `--edition regular`; active-deployment state (`/arkdep/active`, `/arkdep/deployments`) lived inside the read-only snapshot, so writes hit EROFS; the previous deployment was hardcoded as `deps[1]` instead of stepping from the active one; `dankos-boot-guard` switched Limine back but never rebooted.
- Fix: state moved to `/boot/dankos/active` with the `/@` sysroot mounted for RO-deployment rollback; step from active; guard reboots after fallback (`97ccf17`, stacked branch).
- Proof: UEFI VM from a clean 29.1 Immutable install, 15 PASS / 0 FAIL. Reports `/var/tmp/dankos-fulltest/reports/rollback-verify-20261231-183345.md` and `rollback-verify-20261231-185329.md`; `/home` mount and sentinel `dankos-29.1-preserve-sentinel` checked on every boot.
- Still open: boot guard calls `systemctl` before the system bus is up ("Failed to connect to system scope bus") on the bad boot; recovery still works.

## 2026-12-31: Test harness reported false FAILs on rollback
- Symptom: rollback #1 and #2 marked FAIL with `target=` empty.
- Cause: the harness read the deployment name from the last output line, which was the shell prompt (`DANK_PROMPT#` plus OSC 3008 escapes), and never ran `findmnt /home`.
- Fix: strip escapes and prompt lines, accept only an exact `dankos-...` id line, log `cat /proc/cmdline`, `findmnt -no SOURCE,FSROOT,OPTIONS /home`, and the sentinel after every boot.
- Lesson: never call a test passed unless the report file says PASS.

## 2026-12-31: ISO build, attempt 1: "target not found: dankos-design"
- Cause: inline package build installed a package depending on `dankos-design` before `dankos-design` was built into the local repo.
- Fix: build order and local repo setup in the stacked branch.

## 2026-12-31: ISO build, attempt 2: welcome-picker missing in package()
- Symptom: `install: cannot stat '/build/tools/welcome-picker/target/release/welcome-picker'`.
- Cause: `CARGO_TARGET_DIR` points at `${srcdir}/target`, so the binary is never in the source tree.
- Fix: install from `${srcdir}/target/release/welcome-picker` in `packaging/dankos-welcome/PKGBUILD` (`ca3aed6`).

## 2026-12-31: ISO build, attempt 3: Dank Builder UI CMake could not write its build dir
- Symptom: `Unable to (re)create the private pkgRedirects directory: /build/tools/dank-builder/ui/build/...`.
- Cause: `packaging/dankos-dankbuilder/PKGBUILD` built CMake inside the read-only source tree (`-B ui/build`).
- Fix: `cmake -S ui -B "${srcdir}/ui-build"` and install from there; removed unused `toml` dependency from `tools/dank-builder` (`55973cf`).
- Proof: clippy `-D warnings` clean and 16 tests pass with rustc 1.101.

## 2026-12-31: ISO build, attempt 4: CMake could not find Qt6
- Cause: `scripts/build-iso.sh` also builds the Dank Builder UI directly, and the container only had cmake/gcc, not Qt.
- Fix: add `qt6-base qt6-svg qtermwidget` to all three pacman lines in `scripts/build-iso.sh` (`961bfcb`).

## 2026-12-31: ISO build, attempt 5 prep: git missing; /etc/shadow arithmetic error
- Symptom: `scripts/fetch-hermes.sh: git: command not found` (exit 127) and `profiledef.sh: /etc/shadow: arithmetic syntax error`.
- Cause: the workflows only install `archiso limine`; `build-iso.sh` sourced `profiledef.sh` without `file_permissions` being an associative array, so `["/etc/shadow"]` was treated as an arithmetic index.
- Fix: add `git python` to the pacman line in both `build-*-iso.yml` workflows, and `git python squashfs-tools curl` to `build-iso.sh`; `declare -A file_permissions=()` before sourcing (`b00e916`). Not declared inside profiledef.sh itself, because mkarchiso sources it inside a function and `declare` there would make it local.
- Proof: locally reproduced the old error by sourcing without declare; with the fix, both profiles give `/etc/shadow` and `/etc/gshadow` `0:0:400` and appended Freefall entries resolve; `build-immutable-profile.sh --check` passes; `fetch-hermes.sh` stages Hermes v1.1.2.
- Lesson: before each ISO rebuild, audit every command the build scripts call against what the container installs.

## 2027-01-01: ISO build, attempt 5: pacstrap "conflicting files"
- Symptom: `error: failed to commit transaction (conflicting files)` in mkarchiso on both editions (runs 53093503592, 53093505426), e.g. `dankos-dankbuilder: .../usr/bin/dank-builder exists in filesystem`, `tokens.json exists in both 'dankos-dankbuilder' and 'dankos-design'`, `calamares: .../modules/fstab/main.py exists in filesystem`.
- Cause: mkarchiso copies `airootfs/` before installing packages, so any file both shipped in `airootfs/` and owned by a package conflicts. Dank Builder was installed three ways (its package, a direct cargo/cmake copy in `scripts/build-iso.sh`, and files committed in `airootfs/`); `dankos-design` and `dankos-dankbuilder` both shipped `tokens.json` and `dank-builder.svg`; Welcome and Package Installer files were also duplicated in `airootfs/`; our patched Calamares `fstab/main.py` overrides a file the `calamares` package owns.
- Fix: packages are the single source. Removed the direct Dank Builder build from `build-iso.sh` and its Qt build deps; removed `tokens.json` and the svg from `dankos-dankbuilder` (now depends on `dankos-design`); removed the duplicated Dank Builder, Welcome and Package Installer files from `airootfs/`, moving `keybinds.txt` and `dankos-package-installer.desktop` into `packaging/`; added `NoExtract = usr/lib/calamares/modules/fstab/main.py` to the profile `pacman.conf` so our patched file wins.
- Proof: a local audit comparing every `${pkgdir}` path in `packaging/*/PKGBUILD` against the files in `airootfs/` finds zero conflicts; `build-immutable-profile.sh --check` and `build-cinnamon-profile.sh --check` pass.
- Lesson: never ship a file in `airootfs/` that a package also installs. Run the audit before every ISO build.

## 2027-01-01 — ISO attempt 6: mkarchiso "Failed to set permissions ... dank-builder-mcp. Outside of valid path"
- Symptom: both ISO workflows (runs 53098822186, 53098824391) failed at mkarchiso with `Failed to set permissions on '.../airootfs/usr/bin/dank-builder-mcp'. Outside of valid path.`
- Root cause: 950b116 moved the Dank Builder binaries from airootfs into the dankos-dankbuilder package, but profiledef.sh still listed the five `/usr/bin/dank-builder*` paths in file_permissions. mkarchiso applies file_permissions to the airootfs path before pacstrap files count, so the missing paths fail.
- Fix: removed the five stale `/usr/bin/dank-builder*` entries from editions/calamares-iso/archiso-profile/profiledef.sh. The package installs them 755 itself.
- Verified: profiledef.sh parses, build-immutable-profile.sh --check passes, sync-iso-packages.sh --check passes; GitHub ISO rerun pending.

## 2027-01-01 — ISO attempt 7: pacstrap conflict on calamares fstab/main.py
- Symptom: both ISO workflows (53106209974, 53106212440) failed at pacstrap: `calamares: .../airootfs/usr/lib/calamares/modules/fstab/main.py exists in filesystem`.
- Root cause: pacman's file-conflict check still fires for a NoExtract path, so NoExtract in the profile pacman.conf (950b116) did not stop the clash with our patched main.py in airootfs.
- Fix: moved the patched file to airootfs/usr/share/dankos/calamares/fstab/main.py, dropped the NoExtract line, and customize_airootfs.sh (runs after pacstrap) installs it over /usr/lib/calamares/modules/fstab/main.py.
- Verified: customize_airootfs.sh parses, build-immutable-profile.sh --check passes. GitHub ISO rerun NOT started (the one allowed rerun was used); needs Matt's yes.
