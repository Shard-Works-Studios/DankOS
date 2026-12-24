# DankOS kernel builds + Limine "EAC Anti-Cheat Mode" — research blueprint

Staged: Dec 24, 2026 (CT). Repo inspected read-only at `Shard-Works-Studios/DankOS` commit `e7a2980`.
Nothing in `/workspace/custom-gaming-os/repo/` was changed.
Upstream sources checked: `CachyOS/linux-cachyos` @ `22b77e2` (Dec 22, 2026), Limine trunk @ `1f2544b` (Dec 23, 2026), Arch `limine` 12.12.0.

---

## TL;DR

1. **Kernel CI:** the repo's `build-kernels.yml` has **never been run** (no runs on GitHub). It would most likely fail or produce a bad kernel because of 3 real problems (below). The staged workflow + script fix them. Not yet proven by a real GitHub Actions run.
2. **EAC Mode in Limine — honest blocker #1 (keys):** Epic only accepts a kernel/boot chain signed by a key on its **well-known list**. Keys you make yourself with `sbctl` or enroll as MOK do **not** count. DankOS has no key on that list, and shipping CachyOS's signed EAC binaries would break the "zero CachyOS binary packages" rule. **So Fortnite cannot pass EAC on DankOS today.**
3. **EAC Mode in Limine — honest blocker #2 (bootloader):** CachyOS's EAC guide says plainly: *"EAC requires a boot manager that verifies everything it loads against the Secure Boot database and measures it into the TPM. systemd-boot does this, Limine does not."* and *"Booting it through Limine or GRUB does not pass the EAC checks."* A normal Limine `protocol: linux` entry called "DankOS (EAC Anti-Cheat Mode)" would **not** work for EAC.
4. **Closest match to what Matt asked for:** put **"DankOS (EAC Anti-Cheat Mode)"** in the Limine menu, but make it use Limine's `protocol: efi_boot_entry`. That makes Limine set UEFI `BootNext` to a separate firmware entry **"DankOS EAC"** and warm-reboot, so the firmware itself starts a trusted, signed **systemd-boot**, which boots the trusted, signed EAC kernel. The user picks it in the Limine menu "just like normal boots"; the only difference is one quick extra restart. Limine stays the default bootloader. This is the same hand-off CachyOS uses for Limine users (`eac-setup boot`), just triggered from the menu. **Not tested end-to-end** (no trusted signed files exist for DankOS yet).

---

## Part 1 — Source-built linux-cachyos / linux-cachyos-deckify in GitHub Actions

### What the repo has now
- `.github/workflows/build-kernels.yml`: manual trigger, `ubuntu-latest` + `archlinux:latest` container, small disk cleanup, runs `packaging/kernels/build-kernels.sh`, uploads artifact for 7 days. No public release. Good.
- `gh run list --workflow build-kernels.yml`: **no runs**. It has never been tested.
- The ISO currently ships the stock Arch `linux` kernel (`packages.x86_64`), not linux-cachyos.

### Upstream PKGBUILD facts (linux-cachyos 7.4.0, Dec 22, 2026)
| Setting | Upstream default | Meaning |
|---|---|---|
| `_processor_opt` | empty | empty = **native** (optimized for the CPU that builds it) |
| `_use_auto_optimization` | **does not exist anymore** | only left in old helper scripts; setting it does nothing |
| `_cpusched` | `cachyos` | the default kernel enables BORE |
| `_use_llvm_lto` | `thin` (desktop), `none` (deckify) | Thin LTO = slower build, more RAM/disk |
| `_build_debug` | `no` | no huge debug package |
| `_build_nvidia_open`, `_build_zfs`, ... | `no` (desktop/deckify) | `yes` only in `linux-cachyos-eac` |
| Rust | `rust`, `rust-src`, `rust-bindgen` in makedepends | kernel 7.x builds Rust code |
| Source signature | `.tar.gz.asc` + 3 `validpgpkeys` | can be verified instead of skipped |

### Problems found in the current pipeline
1. **Wrong CPU target (serious):** the script sets `_use_auto_optimization=no`, which no longer exists, and never sets `_processor_opt`. So the kernel is built **native for the GitHub runner's CPU**. GitHub runners use different server CPUs; a kernel built for a newer CPU can crash at boot ("illegal instruction") on an older CPU. Fix: `_processor_opt=generic_v3`.
2. **Disk space risk:** GitHub docs list `ubuntu-latest` for **public** repos as 4 vCPU, 16 GB RAM, **14 GB SSD**. A kernel build tree is commonly well over 10 GB, and `both` builds two kernels in one job. The current cleanup is small. Fix: bigger cleanup, build each kernel in its **own matrix job**, delete each kernel's `src/`+`pkg/` after packaging, print `df -h`.
3. **Supply chain:** `--skippgpcheck` skips checking the upstream source signature. Fix: import the 3 upstream keys and let makepkg verify (fallback switch `VERIFY_PGP=no`).

Also: `makepkg -s` installs missing makedepends itself, so Rust/Clang get installed; the staged script lists them explicitly anyway so failures are clearer.

### CPU level choice: x86-64-v3 vs generic
- **x86-64-v3** needs AVX2 etc. Steam Deck = AMD Zen 2, which supports v3. Any desktop that can run an RTX 3060 is from 2013 or later and supports v3 in practice (Intel Haswell 2013+, AMD Zen+). v3 is the default CachyOS uses for modern CPUs and is the staged default.
- **generic (x86-64-v1)** runs on everything but is slower. Offered as `generic_v1`/`generic_v2` workflow choices.
- The staged script checks the built `.config` has the expected `CONFIG_X86_64_VERSION`.

### CachyOS policy compliance
- **Trademark Policy §3.1 (Community Packages):** keeping the package name `linux-cachyos` is allowed if the package is built from CachyOS-published sources, is clearly described as an **unofficial, community-maintained package not provided or supported by CachyOS**, and the name is not used as DankOS branding. The staged `BUILD-NOTICE.txt` keeps this wording and adds the upstream revision.
- **Trademark Policy §4.1:** no CachyOS name/logo in OS name, boot screen, installer, `os-release`, theme. DankOS complies.
- **Repository Usage Policy §6–7:** no CachyOS repos, mirrors, or packages from them, and no tools/docs that guide users to enable them. Building from the GitHub source recipes is fine. **But this matters for EAC:** downloading CachyOS's pre-signed `linux-cachyos-eac` / `systemd-boot-cachyos-signed` packages from CachyOS repos would be exactly what §6 forbids for a distributed OS.

### Staged files
- `kernel-ci/build-kernels.yml` + `.patch` → goes to `.github/workflows/build-kernels.yml`
- `kernel-ci/build-kernels.sh` + `.patch` → goes to `packaging/kernels/build-kernels.sh`
- Checked: `bash -n` and `shellcheck` clean on the script; YAML parses. **Not run** (no Docker on this box, and no workflow was triggered — triggering is a push/dispatch action that needs Matt's yes).

### Not included on purpose
- `linux-cachyos-eac` as a build target: with `_eac=yes` the PKGBUILD **stops** unless `_eac_sbsign_key` and `_eac_sbsign_cert` are set, and says *"Only images signed with a key on Epic's well-known list pass the EAC checks."* Building it unsigned is pointless for EAC, and DankOS has no trusted key. Add it only after Epic adds a DankOS key.

---

## Part 2 — Epic Easy Anti-Cheat Linux v2

### Timeline (primary: onlineservices.epicgames.com)
- **Oct 14, 2026** — "Awesome Gaming on Linux Without Cheating": announces EAC Linux v2 and lists the 8 requirements and the well-known key list.
- **Dec 2, 2026** — "EAC Linux v2 Brings Fortnite to Linux in Beta": Fortnite (Windows build via Proton) available through the Epic Games Launcher on distros that meet the requirements. Epic thanks Bazzite, CachyOS, Fedora, Nobara, Omarchy and Ubuntu, and says it has successfully tested Bazzite, CachyOS, Fedora, Omarchy and Ubuntu. Steam Deck/Steam Machine: not supported (no Secure Boot). Tournaments: not supported on Linux. No kernel driver is installed.

### The 8 requirements (Epic, Oct 14, 2026) and exact settings
| # | Requirement | What it means for DankOS | Exact setting |
|---|---|---|---|
| 1 | Signed kernel & kernel modules | Kernel signed with a well-known key; modules signed by the kernel build, no DKMS | Kernel built with `MODULE_SIG`, `MODULE_SIG_ALL`, `MODULE_SIG_FORCE`, `INTEGRITY_MACHINE_KEYRING` off, `SECONDARY_TRUSTED_KEYRING_SIGNED_BY_BUILTIN` on (so MOKs can't sign modules); cmdline `module.sig_enforce=1` |
| 2 | TPM 2.0 | Enabled in firmware (AMD fTPM / Intel PTT is fine) | firmware setting |
| 3 | Secure Boot | Enabled, and **only well-known keys** used to boot | firmware setting + trusted signatures |
| 4 | Measured boot | Boot manager must measure what it loads into the TPM | systemd-boot does this by default; Limine 12 can measure (opt-in `measured_boot`, forced under SB with enrolled config hash) but does not do the firmware signature check on kernels it loads |
| 5 | IOMMU | Enabled in firmware, passthrough disabled | `iommu.passthrough=0 intel_iommu=on`; kernel config `INTEL_IOMMU_DEFAULT_ON`, `IOMMU_DEFAULT_PASSTHROUGH` off, `PCI_ACS_OVERRIDE` off |
| 6 | Lockdown integrity | Explicitly enabled at boot | `lockdown=integrity` (+ `LOCK_DOWN_KERNEL_FORCE_INTEGRITY`) |
| 7 | Kexec disabled | Explicitly disabled at boot | `sysctl.kernel.kexec_load_disabled=1` |
| 8 | BPF LSM | BPF LSM loaded and active | `lsm=landlock,lockdown,yama,integrity,bpf` |

Exact EAC command line (from the `linux-cachyos-eac` PKGBUILD comment and the CachyOS EAC guide):
```
lockdown=integrity lsm=landlock,lockdown,yama,integrity,bpf iommu.passthrough=0 intel_iommu=on module.sig_enforce=1 sysctl.kernel.kexec_load_disabled=1
```
Note: the list has **no apparmor** and uses `iommu.passthrough=0` (not `iommu=pt`). `intel_iommu=on` is what CachyOS uses on both Intel and AMD.

### Epic's well-known key list — exact answer on custom keys
Epic's published list (Oct 14, 2026): Canonical Ltd. Master CA (Ubuntu, Mint), Fedora Secure Boot CA, Universal Blue (Bazzite, Bluefin, Aurora), Debian Secure Boot CA, openSUSE Secure Boot CA, SUSE Linux Enterprise Secure Boot CA, Rocky Linux Secure Boot Root CA, Microsoft UEFI CA (shim), AlmaLinux Secure Boot CA.

Epic: *"Which Linux distros are compatible... Any distro that meets the requirements..., including Secure Boot enabled with a key we recognize."*

**Custom user keys do NOT pass.** Evidence:
- The `linux-cachyos-eac` PKGBUILD: *"Only images signed with a key on Epic's well-known list pass the EAC checks."*
- CachyOS EAC guide: with Limine UKIs, *"the EAC kernel is packed into a new image that sbctl signs with your own key, which EAC does not accept."* And rEFInd/GRUB *"is signed with your own key, which EAC does not accept."*
- Epic allows your own keys **only for other boot entries**: *"you can easily toggle between an anti-cheat compatible boot path... and one that you control yourself using your own keys."* And if you boot via shim, custom keys must not be MOKs, because *"all enrolled MOKs are typically trusted for kernel module signature verification... EAC Linux v2 requires that they are all well-known."*

CachyOS and Omarchy are not on the Oct 14 list, but Epic says both were tested successfully on Dec 2, so their keys were presumably added later. Both use a distro-owned key held by the project (Omarchy: HSM-backed "Omarchy Secure Boot Signing 1"), and users enroll that distro CA into their Secure Boot `db` next to their own keys.

### How CachyOS handles Limine users (the model for DankOS)
- Limine stays default. A **CachyOS-signed systemd-boot** is copied to `/boot/EFI/cachyos-eac/` and gets its own firmware entry "CachyOS EAC" (`efibootmgr --create-only`, boot order unchanged).
- systemd-boot reads `/boot/loader/entries/cachyos-eac.conf` with the EAC kernel at `/<machine-id>/linux-cachyos-eac/vmlinuz` and the EAC command line; `loader.conf` sets `timeout 0`.
- To play: `efibootmgr --bootnext <CachyOS EAC>` and reboot. Next reboot goes back to Limine.
- Never re-sign the EAC kernel or signed systemd-boot with sbctl.

### DankOS design: Limine menu entry that hands off
Limine 12 has `protocol: efi_boot_entry` with `entry: <firmware entry name>`. Source `common/protos/efi_boot_entry.c`: it finds the firmware entry by name, sets `BootNext`, and warm-reboots. So:

```
/DankOS
    protocol: linux
    kernel_path: boot():/vmlinuz-linux
    cmdline: root=UUID=<uuid> rootflags=subvol=/@ rw quiet splash
    module_path: boot():/initramfs-linux.img

/DankOS (EAC Anti-Cheat Mode)
    comment: For Fortnite and other EAC v2 games. Restarts once, then boots the locked-down EAC kernel.
    protocol: efi_boot_entry
    entry: DankOS EAC
```
Flow: pick EAC Mode in Limine → quick restart → firmware starts signed systemd-boot "DankOS EAC" → signed EAC kernel with EAC flags → after gaming, reboot → Limine again.

Why not `protocol: efi` (chainload) of the signed kernel/systemd-boot? Limine does let the firmware verify a chainloaded EFI image, but Limine itself (signed with the user's own key) would still be part of that boot session, and it is unverified whether EAC accepts that. The BootNext restart keeps Limine out of the EAC boot chain, which is the path CachyOS documents.

Why not a direct `protocol: linux` entry? CachyOS says booting the EAC kernel through Limine does not pass.

### Extra issue found in the current installer
`dankos-install-limine` picks `linux-cachyos` only if `/boot/vmlinuz-linux-cachyos` exists, else `linux`. Kernel packages install the image to `/usr/lib/modules/<ver>/vmlinuz`; it only lands in `/boot` if an install hook copies it. If the copy hasn't happened when the script runs, the config points at `vmlinuz-linux` even when linux-cachyos is installed. The staged patch checks both locations. (Not reproduced in a VM here.)

### Roadmap to make EAC real on DankOS (needs Matt's decisions)
1. **Get a DankOS signing key trusted by Epic** — contact `linux-gaming@epicgames.com` (Epic invites distro maintainers; goal is an open-source list with community PRs). This is an outside contact: needs Matt's explicit yes. Alternative: wait for the open list.
2. Keep the signing private key offline/HSM; sign the EAC kernel EFI image and a systemd-boot build with it in CI using GitHub secrets (never commit keys).
3. Build `linux-cachyos-eac` from source with the signed NVIDIA open modules (`_build_nvidia_open=yes`) so the RTX 3060 works in EAC Mode (DKMS modules won't load).
4. Setup tool `dankos-eac-setup` (future): enroll own sbctl keys + Microsoft keys + DankOS EAC CA, sign Limine with own key, install signed systemd-boot copy to `/boot/EFI/dankos-eac/`, create firmware entry "DankOS EAC", write the systemd-boot entry, then re-run `dankos-install-limine` so the menu entry appears. Warn about BitLocker recovery / TPM-bound LUKS.
5. Test in a UEFI + TPM VM (OVMF + swtpm) — this box has no KVM.
6. **Steam Deck:** Epic says not supported; CachyOS warns enrolling keys can leave a Deck unbootable. EAC Mode should be hidden/blocked on Steam Deck.

---

## dankos-eac-check
`eac-limine/dankos-eac-check`: read-only, plain-English PASS/FAIL/WARN for the 8 Epic requirements + 2 extras (loaded modules signed; EAC command line present) + a warning if the boot was started by Limine. Exit 0 only if all pass.
Tested on this box (not UEFI, no TPM): correctly reports failures, BPF LSM passes; `bash -n` + `shellcheck` clean. Tested with mocked "all good" firmware/TPM/cmdline files: 9 pass, only "signed kernel" fails (no signed kernel here), as expected. **Not yet tested on a real EAC boot.**
Note: the signer check only sees the signature on the kernel file on disk; what Epic checks is the TPM event log of the boot. Treat check 1 as a hint, not proof.
