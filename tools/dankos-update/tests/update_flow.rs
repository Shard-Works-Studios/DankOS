use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_dankos-update"))
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dankos-update-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_exec(path: &Path, contents: &str) {
    fs::write(path, contents).unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

fn install_mocks(root: &Path, log: &Path) {
    let bin_dir = root.join("mock-bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let log_s = log.display();

    write_exec(
        &bin_dir.join("checkupdates"),
        &format!(
            "#!/bin/sh\necho checkupdates >> '{log_s}'\necho 'wolfssl 5.7.4-1 -> 5.7.6-1'\necho 'xorg-server 21.1.15-1 -> 21.1.16-1'\nexit 0\n"
        ),
    );
    write_exec(
        &bin_dir.join("flatpak"),
        &format!(
            "#!/bin/sh\necho flatpak \"$@\" >> '{log_s}'\nif [ \"$1\" = remote-ls ]; then echo org.kde.okular; fi\nexit 0\n"
        ),
    );
    write_exec(
        &bin_dir.join("pacman"),
        &format!("#!/bin/sh\necho pacman \"$@\" >> '{log_s}'\nexit 0\n"),
    );
    write_exec(
        &bin_dir.join("snapper"),
        &format!(
            "#!/bin/sh\necho snapper \"$@\" >> '{log_s}'\nif echo \"$@\" | grep -q -- '--print-number'; then echo 42; fi\nexit 0\n"
        ),
    );
    write_exec(
        &bin_dir.join("limine-snapper-sync"),
        &format!("#!/bin/sh\necho limine-snapper-sync >> '{log_s}'\nexit 0\n"),
    );
    write_exec(
        &bin_dir.join("btrfs"),
        &format!("#!/bin/sh\necho btrfs \"$@\" >> '{log_s}'\nexit 0\n"),
    );
    write_exec(
        &bin_dir.join("findmnt"),
        "#!/bin/sh\necho '/dev/sda2[/@]'\nexit 0\n",
    );
    write_exec(&bin_dir.join("notify-send"), "#!/bin/sh\nexit 0\n");
    write_exec(
        &bin_dir.join("touch"),
        &format!("#!/bin/sh\necho touch \"$@\" >> '{log_s}'\n/bin/touch \"$@\"\n"),
    );
}

fn path_with_mocks(root: &Path) -> String {
    format!("{}:/usr/bin:/bin", root.join("mock-bin").display())
}

fn path_mocks_only(root: &Path) -> String {
    root.join("mock-bin").display().to_string()
}

#[test]
fn regular_check_finds_pending_updates() {
    let root = temp_dir("regular-check");
    let log = root.join("cmd.log");
    install_mocks(&root, &log);
    fs::create_dir_all(root.join("etc/dankos")).unwrap();
    fs::write(root.join("etc/os-release"), "VARIANT_ID=regular\n").unwrap();

    let output = Command::new(bin())
        .args(["--edition", "regular", "--check"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .env("DANKOS_UPDATE_ONLINE", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("Pending updates: 3 total (Arch: 2, AUR: 0, Flatpak: 1)"),
        "{stdout}"
    );
}

#[test]
fn regular_check_handles_offline() {
    let root = temp_dir("regular-offline");
    let log = root.join("cmd.log");
    install_mocks(&root, &log);

    let output = Command::new(bin())
        .args(["--edition", "regular", "--check"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .env("DANKOS_UPDATE_OFFLINE", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("No network; skipped update check."),
        "{stdout}"
    );
}

#[test]
fn regular_apply_snapshots_before_pacman() {
    let root = temp_dir("regular-apply");
    let log = root.join("cmd.log");
    install_mocks(&root, &log);
    fs::create_dir_all(root.join(".snapshots")).unwrap();

    let output = Command::new(bin())
        .args(["--edition", "regular", "--apply"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .env("DANKOS_UPDATE_ONLINE", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    let log_text = fs::read_to_string(&log).unwrap();
    let snap = log_text.find("snapper").expect("snapper missing");
    let upgrade = log_text.find("-Syu").expect("pacman upgrade missing");
    assert!(
        snap < upgrade,
        "snapshot must happen before pacman upgrade:\n{log_text}"
    );
    assert!(log_text.contains("--type pre"), "{log_text}");
    assert!(log_text.contains("--type post"), "{log_text}");
    assert!(log_text.contains("limine-snapper-sync"), "{log_text}");
    let state = fs::read_to_string(root.join("var/lib/dankos/last-update")).unwrap();
    assert!(state.contains("pre_snapshot=42"), "{state}");
}

#[test]
fn regular_rollback_restores_pre_snapshot() {
    let root = temp_dir("regular-rollback");
    let log = root.join("cmd.log");
    install_mocks(&root, &log);
    fs::create_dir_all(root.join("var/lib/dankos")).unwrap();
    fs::write(
        root.join("var/lib/dankos/last-update"),
        "pre_snapshot=42\nreboot_required=1\nlast_result=success\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .args(["--edition", "regular", "--rollback"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(
        stdout.contains("Rollback staged for snapshot 42. Reboot to finish."),
        "{stdout}"
    );
    let log_text = fs::read_to_string(&log).unwrap();
    assert!(
        log_text.contains("snapper -c root rollback 42"),
        "{log_text}"
    );
    assert!(log_text.contains("limine-snapper-sync"), "{log_text}");
}

#[test]
fn regular_apply_refuses_without_snapshot() {
    let root = temp_dir("regular-nosnap");
    let log = root.join("cmd.log");
    install_mocks(&root, &log);
    write_exec(
        &root.join("mock-bin/snapper"),
        "#!/bin/sh\necho snapper-fail >&2\nexit 1\n",
    );
    fs::remove_file(root.join("mock-bin/btrfs")).ok();

    let output = Command::new(bin())
        .args(["--edition", "regular", "--apply"])
        .env("PATH", path_mocks_only(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .env("DANKOS_UPDATE_ONLINE", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("refusing to update without a snapshot"),
        "{stderr}"
    );
    let log_text = fs::read_to_string(&log).unwrap_or_default();
    assert!(!log_text.contains("pacman -Syu"), "{log_text}");
}

#[test]
fn immutable_apply_stages_deployment_and_rollback() {
    let root = temp_dir("immutable-apply");
    let log = root.join("cmd.log");
    install_mocks(&root, &log);
    fs::create_dir_all(root.join("etc/dankos")).unwrap();
    fs::write(
        root.join("etc/dankos/immutable.conf"),
        "DANKOS_EDITION=\"immutable\"\nARKDEP_DEPLOYMENTS_DIR=\"/arkdep/deployments\"\nARKDEP_KEEP_DEPLOYMENTS=\"3\"\n",
    )
    .unwrap();
    fs::write(root.join("etc/os-release"), "VARIANT_ID=immutable\n").unwrap();
    fs::create_dir_all(root.join("arkdep/deployments/dankos-initial/rootfs")).unwrap();
    fs::create_dir_all(root.join("var/lib/pacman")).unwrap();
    fs::write(root.join("var/lib/pacman/stamp"), "old\n").unwrap();
    fs::create_dir_all(root.join("boot")).unwrap();
    fs::write(root.join("boot/vmlinuz-linux"), "kernel\n").unwrap();
    fs::write(root.join("boot/initramfs-linux.img"), "initramfs\n").unwrap();
    fs::create_dir_all(root.join("usr/local/bin")).unwrap();
    write_exec(
        &root.join("usr/local/bin/dankos-arkdep-limine-sync"),
        &format!(
            "#!/bin/sh\necho limine-sync >> '{}'\nexit 0\n",
            log.display()
        ),
    );

    let check = Command::new(bin())
        .args(["--edition", "immutable", "--check"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .env("DANKOS_UPDATE_ONLINE", "1")
        .output()
        .unwrap();
    let check_out = String::from_utf8_lossy(&check.stdout);
    assert!(check.status.success(), "{check_out}");
    assert!(
        check_out.contains("Pending updates: 3 total (OS: 2, Flatpak: 1)"),
        "{check_out}"
    );

    let apply = Command::new(bin())
        .args(["--edition", "immutable", "--apply"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .env("DANKOS_UPDATE_ONLINE", "1")
        .output()
        .unwrap();
    let apply_out = String::from_utf8_lossy(&apply.stdout);
    let apply_err = String::from_utf8_lossy(&apply.stderr);
    assert!(apply.status.success(), "{apply_out}\n{apply_err}");

    let deps: Vec<_> = fs::read_dir(root.join("arkdep/deployments"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        deps.iter()
            .any(|name| name.starts_with("dankos-") && name != "dankos-initial"),
        "{deps:?}"
    );
    let log_text = fs::read_to_string(&log).unwrap();
    assert!(log_text.contains("pacman"), "{log_text}");
    assert!(log_text.contains("limine-sync"), "{log_text}");

    let rollback = Command::new(bin())
        .args(["--edition", "immutable", "--rollback", "dankos-initial"])
        .env("PATH", path_with_mocks(&root))
        .env("DANKOS_UPDATE_PREFIX", &root)
        .output()
        .unwrap();
    let rb_out = String::from_utf8_lossy(&rollback.stdout);
    let rb_err = String::from_utf8_lossy(&rollback.stderr);
    assert!(rollback.status.success(), "{rb_out}\n{rb_err}");
    assert!(
        rb_out.contains("Rollback staged for 'dankos-initial'"),
        "{rb_out}"
    );
}
