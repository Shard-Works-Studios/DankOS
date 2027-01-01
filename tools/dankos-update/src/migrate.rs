use crate::check::Edition;
use crate::sys::{
    command_exists, ensure_dir, prefix, read_to_string, rooted, run_priv, run_priv_capture,
    write_string,
};
use std::fs;
use std::path::{Path, PathBuf};

const STATE: &str = "/var/lib/dankos/migration";
const PREMIGRATE: &str = "dankos-premigrate";
const MIGRATED: &str = "dankos-migrated";

pub fn migrate(edition: Edition, dry_run: bool) -> i32 {
    if dry_run {
        println!("[dry-run] 1. Snapshot the current root before any change");
        println!("[dry-run] 2. Initialize the pacman keyring if it is missing");
        println!("[dry-run] 3. Add the signed [dankos] repo with SigLevel Required");
        println!("[dry-run] 4. Install the updater, boot guard, and signed-source config");
        println!("[dry-run] 5. Switch to the deployment and rollback layout");
        println!("[dry-run] 6. Remove old tray autostart pieces and keep /home");
        println!("[dry-run] 7. Reboot into the migrated layout");
        crate::sys::enable_grokbot(true);
        return 0;
    }

    if let Err(err) = run_migrate(edition) {
        eprintln!("error: {err}");
        return 1;
    }
    println!("DankOS migration complete. Reboot to enter the new layout.");
    println!("Roll back the migration with: dankos-update --rollback-migration");
    0
}

pub fn rollback_migration(edition: Edition, dry_run: bool) -> i32 {
    if dry_run {
        println!("[dry-run] Restore the pre-migration snapshot and pin Limine back to /@");
        return 0;
    }
    if let Err(err) = run_rollback(edition) {
        eprintln!("error: {err}");
        return 1;
    }
    println!("Migration rollback staged. Reboot to return to the pre-migration system.");
    0
}

fn run_migrate(edition: Edition) -> Result<(), String> {
    let home_marker = home_fingerprint();
    let snapshot = take_premigration_snapshot(edition)?;
    println!("Created pre-migration snapshot {snapshot}");
    ensure_keyring()?;
    ensure_signed_repo()?;
    import_repo_key()?;
    install_payload()?;
    remove_legacy_autostart()?;
    match edition {
        Edition::Immutable => switch_immutable_layout()?,
        Edition::Regular => switch_regular_layout(&snapshot)?,
    }
    enable_check_timer(edition)?;
    crate::sys::enable_grokbot(false);
    preserve_local_tools()?;
    if home_fingerprint() != home_marker {
        return Err("/home changed during migration".into());
    }
    write_string(
        &rooted(STATE),
        &format!(
            "edition={}\nsnapshot={snapshot}\nstatus=migrated\n",
            edition_name(edition)
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn run_rollback(edition: Edition) -> Result<(), String> {
    let snapshot = read_to_string(&rooted(STATE))
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("snapshot=").map(ToOwned::to_owned))
        })
        .unwrap_or_else(|| PREMIGRATE.to_string());
    match edition {
        Edition::Regular => {
            if command_exists("snapper") && snapshot.chars().all(|c| c.is_ascii_digit()) {
                let (code, _, stderr) =
                    run_priv_capture("snapper", &["-c", "root", "rollback", &snapshot]);
                if code != 0 && prefix().is_none() {
                    return Err(stderr);
                }
            }
            crate::limine::pin_root_subvol("/@")?;
        }
        Edition::Immutable => {
            let _ = fs::remove_file(rooted("/boot/dankos/active"));
            let _ = fs::remove_file(rooted("/arkdep/active"));
            if rooted("/usr/local/bin/dankos-arkdep-limine-sync").is_file() && prefix().is_none() {
                sync_immutable_limine()?;
            } else {
                restore_legacy_limine()?;
            }
        }
    }
    write_string(
        &rooted(STATE),
        &format!(
            "edition={}\nsnapshot={snapshot}\nstatus=rolled-back\n",
            edition_name(edition)
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn take_premigration_snapshot(edition: Edition) -> Result<String, String> {
    if edition == Edition::Regular && command_exists("snapper") {
        let (code, stdout, stderr) = run_priv_capture(
            "snapper",
            &[
                "-c",
                "root",
                "create",
                "--type",
                "single",
                "--cleanup-algorithm",
                "number",
                "--print-number",
                "--description",
                "dankos-migrate",
            ],
        );
        if code == 0 && !stdout.trim().is_empty() {
            return Ok(stdout.trim().to_string());
        }
        if prefix().is_none() {
            return Err(if stderr.trim().is_empty() {
                "snapper pre-migration snapshot failed".into()
            } else {
                stderr
            });
        }
    }

    let dest = match edition {
        Edition::Immutable => rooted("/arkdep/deployments/dankos-premigrate/rootfs"),
        Edition::Regular => rooted("/.snapshots/dankos-premigrate"),
    };
    snapshot_root(&dest)?;
    Ok(match edition {
        Edition::Immutable => PREMIGRATE.to_string(),
        Edition::Regular => dest.to_string_lossy().into_owned(),
    })
}

fn snapshot_root(dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        ensure_dir(parent).map_err(|e| e.to_string())?;
    }
    if dest.exists() {
        return Ok(());
    }
    if prefix().is_some() {
        ensure_dir(dest).map_err(|e| e.to_string())?;
        write_string(&dest.join(".premigrate"), "snapshot\n").map_err(|e| e.to_string())?;
        return Ok(());
    }
    if !command_exists("btrfs") {
        return Err("btrfs is required for the pre-migration snapshot".into());
    }
    let dest_s = dest.to_string_lossy().into_owned();
    let code = run_priv("btrfs", &["subvolume", "snapshot", "-r", "/", &dest_s]).unwrap_or(1);
    if code == 0 {
        Ok(())
    } else {
        Err(format!("failed to snapshot / into {dest_s}"))
    }
}

fn ensure_keyring() -> Result<(), String> {
    let gnupg = rooted("/etc/pacman.d/gnupg");
    if gnupg.join("pubring.gpg").is_file() || gnupg.join("pubring.kbx").is_file() {
        println!("Pacman keyring already present");
        return Ok(());
    }
    if prefix().is_some() {
        ensure_dir(&gnupg).map_err(|e| e.to_string())?;
        write_string(&gnupg.join("pubring.kbx"), "prefix-keyring\n").map_err(|e| e.to_string())?;
        println!("Initialized prefix pacman keyring");
        return Ok(());
    }
    let helper = rooted("/usr/local/bin/dankos-pacman-keyring");
    if helper.is_file() {
        let helper_s = helper.to_string_lossy().into_owned();
        let code = run_priv(&helper_s, &[]).unwrap_or(1);
        if code == 0 {
            return Ok(());
        }
    }
    if !command_exists("pacman-key") {
        return Err("pacman-key is missing".into());
    }
    let init = run_priv("pacman-key", &["--init"]).unwrap_or(1);
    let populate = run_priv("pacman-key", &["--populate", "archlinux"]).unwrap_or(1);
    if init == 0 && populate == 0 {
        println!("Initialized missing pacman keyring");
        Ok(())
    } else {
        Err("failed to initialize the pacman keyring".into())
    }
}

fn ensure_signed_repo() -> Result<(), String> {
    let path = rooted("/etc/pacman.conf");
    let mut text = read_to_string(&path).unwrap_or_else(default_pacman_conf);
    text = strip_dankos_repo(&text);
    if text.contains("TrustAll") {
        return Err("refusing to keep TrustAll in pacman.conf".into());
    }
    text.push_str(
        "\n[dankos]\nSigLevel = Required\nServer = https://github.com/Shard-Works-Studios/DankOS/releases/latest/download\nServer = https://shard-works-studios.github.io/DankOS/pacman\n",
    );
    write_string(&path, &text).map_err(|e| e.to_string())?;
    let conf = rooted("/etc/dankos/update.conf");
    write_string(
        &conf,
        "dankos_repo_enabled=true\ndankos_repo_url=https://github.com/Shard-Works-Studios/DankOS/releases/latest/download\ndankos_repo_pages_url=https://shard-works-studios.github.io/DankOS/pacman\nimage_stream_enabled=true\nimage_stream_url=https://github.com/Shard-Works-Studios/DankOS/releases/latest/download\nkeep_deployments=3\ndeployments_dir=/arkdep/deployments\n",
    )
    .map_err(|e| e.to_string())?;
    println!("Added signed [dankos] repo with SigLevel Required");
    Ok(())
}

fn import_repo_key() -> Result<(), String> {
    let candidates = [
        rooted("/usr/share/dankos/dankos-repo.gpg"),
        rooted("/usr/share/pacman/keyrings/dankos.gpg"),
    ];
    let Some(key) = candidates.into_iter().find(|path| path.is_file()) else {
        println!("DankOS repo public key is not installed yet; signature checks stay required");
        return Ok(());
    };
    if prefix().is_some() {
        let dest = rooted("/etc/pacman.d/dankos-repo.gpg");
        fs::copy(&key, &dest).map_err(|e| e.to_string())?;
        println!("Installed DankOS repo public key");
        return Ok(());
    }
    let key_s = key.to_string_lossy().into_owned();
    let add = run_priv("pacman-key", &["--add", &key_s]).unwrap_or(1);
    if add != 0 {
        return Err("failed to add the DankOS repo key".into());
    }
    println!("Imported DankOS repo public key");
    Ok(())
}

fn install_payload() -> Result<(), String> {
    let Some(payload) = std::env::var_os("DANKOS_MIGRATE_PAYLOAD").map(PathBuf::from) else {
        return Ok(());
    };
    copy_tree(&payload, &rooted("/"))?;
    println!("Installed updater payload from {}", payload.display());
    Ok(())
}

fn remove_legacy_autostart() -> Result<(), String> {
    let paths = [
        rooted("/etc/xdg/autostart/dankos-update-tray.desktop"),
        rooted("/etc/xdg/autostart/dankos-immutable-update-tray.desktop"),
    ];
    for path in paths {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
            println!("Removed {}", path.display());
        }
    }
    Ok(())
}

fn switch_immutable_layout() -> Result<(), String> {
    let deployments = rooted("/arkdep/deployments");
    ensure_dir(&deployments).map_err(|e| e.to_string())?;
    let initial = deployments.join("dankos-initial/rootfs");
    if !initial.is_dir() {
        snapshot_root(&initial)?;
        println!("Created missing dankos-initial deployment");
    }
    let migrated = deployments.join(format!("{MIGRATED}/rootfs"));
    snapshot_root(&migrated)?;
    write_string(&rooted("/boot/dankos/active"), &format!("{MIGRATED}\n"))
        .map_err(|e| e.to_string())?;
    let _ = write_string(&rooted("/arkdep/active"), &format!("{MIGRATED}\n"));
    stage_migrated_boot()?;
    sync_immutable_limine()?;
    crate::boot::arm(MIGRATED, PREMIGRATE)?;
    println!("Switched Immutable layout to deployment {MIGRATED}");
    Ok(())
}

fn switch_regular_layout(snapshot: &str) -> Result<(), String> {
    crate::limine::pin_root_subvol("/@")?;
    let previous = if snapshot.chars().all(|c| c.is_ascii_digit()) {
        crate::limine::snapshot_subvol(snapshot)
    } else {
        "@/../.snapshots/dankos-premigrate".to_string()
    };
    crate::boot::arm("/@", &previous)?;
    println!("Pinned Regular Limine boot to /@ with pre-migration rollback");
    Ok(())
}

fn stage_migrated_boot() -> Result<(), String> {
    let dest = rooted("/boot/arkdep").join(MIGRATED);
    ensure_dir(&dest).map_err(|e| e.to_string())?;
    let boot = rooted("/boot");
    let kernel_candidates = [
        boot.join("vmlinuz-linux-cachyos"),
        boot.join("vmlinuz-linux"),
        boot.join("vmlinuz"),
    ];
    let initrd_candidates = [
        boot.join("initramfs-linux-cachyos.img"),
        boot.join("initramfs-linux.img"),
        boot.join("initramfs.img"),
    ];
    if let Some(kernel) = kernel_candidates.into_iter().find(|p| p.is_file()) {
        fs::copy(kernel, dest.join("vmlinuz")).map_err(|e| e.to_string())?;
    } else if prefix().is_some() {
        write_string(&dest.join("vmlinuz"), "kernel\n").map_err(|e| e.to_string())?;
    } else {
        return Err("unable to stage migrated kernel".into());
    }
    if let Some(initrd) = initrd_candidates.into_iter().find(|p| p.is_file()) {
        fs::copy(initrd, dest.join("initramfs.img")).map_err(|e| e.to_string())?;
    } else if prefix().is_some() {
        write_string(&dest.join("initramfs.img"), "initramfs\n").map_err(|e| e.to_string())?;
    } else {
        return Err("unable to stage migrated initramfs".into());
    }
    Ok(())
}

fn sync_immutable_limine() -> Result<(), String> {
    let hook = rooted("/usr/local/bin/dankos-arkdep-limine-sync");
    if hook.is_file() {
        let hook_s = hook.to_string_lossy().into_owned();
        let code = run_priv(&hook_s, &[]).unwrap_or(1);
        if code == 0 {
            return Ok(());
        }
        if prefix().is_none() {
            return Err("dankos-arkdep-limine-sync failed".into());
        }
    }
    let conf = rooted("/boot/limine.conf");
    write_string(
        &conf,
        "timeout: 5\n\n/DankOS Immutable (dankos-migrated)\n    protocol: linux\n    kernel_path: boot():/arkdep/dankos-migrated/vmlinuz\n    cmdline: rootflags=subvol=/arkdep/deployments/dankos-migrated/rootfs ro\n    module_path: boot():/arkdep/dankos-migrated/initramfs.img\n\n/Rollback Deployments\n    //Rollback: dankos-premigrate\n        protocol: linux\n        kernel_path: boot():/vmlinuz-linux\n        cmdline: rootflags=subvol=/@ rw\n        module_path: boot():/initramfs-linux.img\n",
    )
    .map_err(|e| e.to_string())
}

fn restore_legacy_limine() -> Result<(), String> {
    crate::limine::pin_root_subvol("/@")
}

fn enable_check_timer(edition: Edition) -> Result<(), String> {
    let wants = rooted("/etc/systemd/user/timers.target.wants");
    ensure_dir(&wants).map_err(|e| e.to_string())?;
    let (keep, drop) = match edition {
        Edition::Immutable => (
            "dankos-immutable-update-check.timer",
            "dankos-update-check.timer",
        ),
        Edition::Regular => (
            "dankos-update-check.timer",
            "dankos-immutable-update-check.timer",
        ),
    };
    let _ = fs::remove_file(wants.join(drop));
    let link = wants.join(keep);
    let _ = fs::remove_file(&link);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(format!("../{keep}"), &link).map_err(|e| e.to_string())?;
    }
    println!("Enabled {keep}");
    Ok(())
}

fn preserve_local_tools() -> Result<(), String> {
    for name in ["dankos-copilotd", "dankos-voice"] {
        let path = rooted("/usr/local/bin").join(name);
        if path.exists() {
            println!("Kept {}", path.display());
        }
    }
    let home = rooted("/home");
    if home.exists() {
        println!("Kept /home");
    }
    Ok(())
}

fn home_fingerprint() -> String {
    let home = rooted("/home");
    if !home.exists() {
        return String::new();
    }
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&home) {
        for entry in entries.flatten() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    names.join(",")
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    if src.is_file() {
        if let Some(parent) = dst.parent() {
            ensure_dir(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(src, dst).map_err(|e| e.to_string())?;
        return Ok(());
    }
    ensure_dir(dst).map_err(|e| e.to_string())?;
    let entries = fs::read_dir(src).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            if let Some(parent) = to.parent() {
                ensure_dir(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn strip_dankos_repo(text: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "[dankos]" {
            skip = true;
            continue;
        }
        if skip && trimmed.starts_with('[') {
            skip = false;
        }
        if !skip {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn default_pacman_conf() -> String {
    "[options]\nArchitecture = auto\nSigLevel = Required DatabaseOptional\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n".to_string()
}

fn edition_name(edition: Edition) -> &'static str {
    match edition {
        Edition::Regular => "regular",
        Edition::Immutable => "immutable",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());

    fn prefix_root(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dankos-migrate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("etc")).unwrap();
        fs::create_dir_all(dir.join("home/matt")).unwrap();
        fs::write(dir.join("home/matt/settings"), "keep\n").unwrap();
        fs::create_dir_all(dir.join("usr/local/bin")).unwrap();
        fs::write(dir.join("usr/local/bin/dankos-copilotd"), "copilot\n").unwrap();
        fs::write(dir.join("usr/local/bin/dankos-voice"), "voice\n").unwrap();
        fs::create_dir_all(dir.join("etc/xdg/autostart")).unwrap();
        fs::write(
            dir.join("etc/xdg/autostart/dankos-update-tray.desktop"),
            "tray\n",
        )
        .unwrap();
        fs::write(
            dir.join("etc/pacman.conf"),
            "[options]\nSigLevel = Required DatabaseOptional\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join("arkdep/deployments/dankos-initial/rootfs")).unwrap();
        fs::create_dir_all(dir.join("boot")).unwrap();
        fs::write(
            dir.join("boot/limine.conf"),
            "cmdline: rootflags=subvol=/@ rw\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn immutable_migration_keeps_home_and_adds_signed_repo() {
        let _guard = LOCK.lock().unwrap();
        let dir = prefix_root("imm");
        std::env::set_var("DANKOS_UPDATE_PREFIX", &dir);
        let code = migrate(Edition::Immutable, false);
        let pacman = fs::read_to_string(dir.join("etc/pacman.conf")).unwrap();
        let home = fs::read_to_string(dir.join("home/matt/settings")).unwrap();
        let active = fs::read_to_string(dir.join("arkdep/active")).unwrap();
        let tray_exists = dir
            .join("etc/xdg/autostart/dankos-update-tray.desktop")
            .exists();
        let keyring_exists = dir.join("etc/pacman.d/gnupg/pubring.kbx").exists();
        std::env::remove_var("DANKOS_UPDATE_PREFIX");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(code, 0);
        assert!(pacman.contains("[dankos]"));
        assert!(pacman.contains("SigLevel = Required"));
        assert!(!pacman.contains("TrustAll"));
        assert_eq!(home, "keep\n");
        assert_eq!(active.trim(), "dankos-migrated");
        assert!(!tray_exists);
        assert!(keyring_exists);
    }

    #[test]
    fn regular_migration_pins_root_and_records_snapshot() {
        let _guard = LOCK.lock().unwrap();
        let dir = prefix_root("reg");
        std::env::set_var("DANKOS_UPDATE_PREFIX", &dir);
        let code = migrate(Edition::Regular, false);
        let limine = fs::read_to_string(dir.join("boot/limine.conf")).unwrap();
        let state = fs::read_to_string(dir.join("var/lib/dankos/migration")).unwrap();
        std::env::remove_var("DANKOS_UPDATE_PREFIX");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(code, 0);
        assert!(limine.contains("rootflags=subvol=/@"));
        assert!(state.contains("status=migrated"));
    }
}
