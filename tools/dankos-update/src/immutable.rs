use crate::check::PendingUpdates;
use crate::config::UpdateConfig;
use crate::notify::notify_progress;
use crate::state::{os_update_needs_reboot, UpdateState};
use crate::sys::{
    command_exists, ensure_dir, prefix, rooted, run_capture, run_inherit, run_priv, write_string,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn apply_immutable(cfg: &UpdateConfig, pending: &PendingUpdates, dry_run: bool) -> i32 {
    if dry_run {
        println!("[dry-run] 1. Keep the running root unchanged");
        if cfg.image_stream_ready() {
            println!("[dry-run] 2. Deploy the optional image stream when arkdep is installed");
        } else {
            println!("[dry-run] 2. Snapshot the current root, apply Arch repo updates inside the new deployment, then mark it read-only");
        }
        println!("[dry-run] 3. Update Flatpak applications on the writable user layer");
        println!("[dry-run] 4. Stage kernel and initramfs, then sync Limine rollback entries");
        println!("[dry-run] 5. Reboot to enter the new deployment");
        crate::sys::enable_grokbot(true);
        return 0;
    }

    if pending.total() == 0 {
        crate::sys::enable_grokbot(false);
        println!("DankOS Immutable is up to date (0 pending updates).");
        return 0;
    }

    crate::progress::step("snapshot", "Saving a restore point");
    let mut progress = notify_progress(None, "Preparing Immutable deployment…");

    if pending.has_os_updates() {
        let result = if cfg.image_stream_ready() {
            deploy_image_stream(cfg)
        } else {
            deploy_repo_update(cfg)
        };
        crate::progress::step("packages", "Updating system packages");
        if let Err(err) = result {
            crate::progress::fail("DANKOS-UPD-DEPLOY", "Could not stage the new system");
            eprintln!("error: {err}");
            let _ = UpdateState {
                pre_snapshot: String::new(),
                reboot_required: false,
                last_result: "failed".into(),
            }
            .save();
            notify_progress(progress.as_deref(), "Immutable update failed");
            return 1;
        }
    }

    if command_exists("flatpak") && pending.flatpak_count() > 0 {
        crate::progress::step("apps", "Updating apps");
        progress = notify_progress(progress.as_deref(), "Updating Flatpak applications…");
        let code = run_inherit("flatpak", &["update", "-y"]).unwrap_or(1);
        if code != 0 {
            crate::progress::fail("DANKOS-UPD-FLATPAK", "App update failed");
            eprintln!("error: Flatpak update failed with status {code}");
            let _ = UpdateState {
                pre_snapshot: String::new(),
                reboot_required: false,
                last_result: "failed".into(),
            }
            .save();
            notify_progress(progress.as_deref(), "Update failed during Flatpak");
            return 1;
        }
    }

    crate::progress::step("boot", "Preparing the next boot");
    progress = notify_progress(progress.as_deref(), "Syncing Limine boot entries…");
    if let Err(err) = sync_limine() {
        crate::progress::fail("DANKOS-UPD-LIMINE", "Could not prepare the next boot");
        eprintln!("error: {err}");
        notify_progress(progress.as_deref(), "Limine sync failed");
        return 1;
    }

    if let Some(active) = list_deployments(cfg).first() {
        let _ = write_active_deployment(active);
        let previous = read_active_deployment().unwrap_or_else(|| "dankos-initial".into());
        let _ = crate::boot::arm(active, &previous);
    }
    prune_deployments(cfg);
    crate::sys::enable_grokbot(false);
    let reboot_required = os_update_needs_reboot(pending, true);
    let _ = UpdateState {
        pre_snapshot: String::new(),
        reboot_required,
        last_result: "success".into(),
    }
    .save();
    notify_progress(
        progress.as_deref(),
        "Immutable update staged. Reboot to enter the new deployment.",
    );
    if reboot_required {
        println!("DankOS Immutable update complete. Reboot to enter the latest deployment.");
    } else {
        println!("DankOS Immutable update complete.");
    }
    0
}

fn deploy_image_stream(cfg: &UpdateConfig) -> Result<(), String> {
    println!("Staging signed image stream from {}", cfg.image_stream_url);
    match crate::stream::fetch_signed_manifest(cfg) {
        Ok(manifest) => {
            println!("Verified image stream manifest ({} bytes)", manifest.len());
            if command_exists("arkdep") {
                let code = run_priv("arkdep", &["deploy"]).unwrap_or(1);
                if code == 0 {
                    return Ok(());
                }
                return Err("arkdep deploy failed".into());
            }
            deploy_repo_update(cfg)
        }
        Err(err) => {
            println!("Signed image stream unavailable ({err}); using signed package deployment");
            deploy_repo_update(cfg)
        }
    }
}

fn deploy_repo_update(cfg: &UpdateConfig) -> Result<(), String> {
    if !command_exists("btrfs") && prefix().is_none() {
        return Err("btrfs is required to stage an Immutable deployment".into());
    }

    let deployments = rooted_deployments(cfg);
    ensure_dir(&deployments).map_err(|e| e.to_string())?;
    save_pacman_db_for_current(cfg)?;

    let id = new_deployment_id();
    let dep_dir = deployments.join(&id);
    let rootfs = dep_dir.join("rootfs");
    ensure_dir(&dep_dir).map_err(|e| e.to_string())?;

    snapshot_current_root(&rootfs)?;
    println!("Created writable deployment {id}");

    update_deployment_packages(&rootfs, cfg)?;
    save_pacman_db(&dep_dir)?;
    stage_boot_files(&id, &rootfs)?;
    set_readonly(&rootfs)?;
    println!("Staged read-only deployment {id}");
    Ok(())
}

fn snapshot_current_root(dest: &Path) -> Result<(), String> {
    if prefix().is_some() {
        ensure_dir(dest).map_err(|e| e.to_string())?;
        let marker = dest.join(".dankos-deployment");
        write_string(&marker, "writable\n").map_err(|e| e.to_string())?;
        if command_exists("btrfs") {
            let src = rooted("/").to_string_lossy().into_owned();
            let dst = dest.to_string_lossy().into_owned();
            let _ = run_priv("btrfs", &["subvolume", "snapshot", &src, &dst]);
        }
        return Ok(());
    }

    let source = current_root_source();
    let dest_s = dest.to_string_lossy().into_owned();
    let code = run_priv("btrfs", &["subvolume", "snapshot", &source, &dest_s]).unwrap_or(1);
    if code == 0 {
        Ok(())
    } else {
        Err(format!("failed to snapshot {source} into {dest_s}"))
    }
}

fn update_deployment_packages(rootfs: &Path, cfg: &UpdateConfig) -> Result<(), String> {
    let mut pacman_args = vec!["-Syu".to_string(), "--noconfirm".to_string()];
    if let Some(conf) = crate::repo::pacman_config_path(cfg) {
        println!("Using optional DankOS repo {}", cfg.dankos_repo_url);
        pacman_args.insert(0, conf.to_string_lossy().into_owned());
        pacman_args.insert(0, "--config".to_string());
    }
    let pacman_refs: Vec<&str> = pacman_args.iter().map(String::as_str).collect();

    if prefix().is_some() {
        let code = run_inherit("pacman", &pacman_refs).unwrap_or(1);
        return if code == 0 {
            Ok(())
        } else {
            Err("pacman update failed inside test prefix".into())
        };
    }

    let mnt = PathBuf::from("/run/dankos-update/rootfs");
    ensure_dir(&mnt).map_err(|e| e.to_string())?;
    bind_mount(rootfs, &mnt)?;
    let _ = fs::create_dir_all(mnt.join("var"));
    let _ = fs::create_dir_all(mnt.join("boot"));
    let _ = fs::create_dir_all(mnt.join("proc"));
    let _ = fs::create_dir_all(mnt.join("sys"));
    let _ = fs::create_dir_all(mnt.join("dev"));
    bind_mount(&rooted("/var"), &mnt.join("var"))?;
    bind_mount(&rooted("/boot"), &mnt.join("boot"))?;
    run_priv(
        "mount",
        &[
            "-t",
            "proc",
            "proc",
            mnt.join("proc").to_str().unwrap_or("/proc"),
        ],
    )
    .map_err(|e| e.to_string())?;
    run_priv(
        "mount",
        &[
            "-t",
            "sysfs",
            "sys",
            mnt.join("sys").to_str().unwrap_or("/sys"),
        ],
    )
    .map_err(|e| e.to_string())?;
    run_priv(
        "mount",
        &[
            "--rbind",
            "/dev",
            mnt.join("dev").to_str().unwrap_or("/dev"),
        ],
    )
    .map_err(|e| e.to_string())?;

    let chroot = mnt.to_string_lossy().into_owned();
    let code = if command_exists("arch-chroot") {
        let mut chroot_args = vec![chroot.as_str(), "pacman"];
        chroot_args.extend(pacman_refs.iter().copied());
        run_priv("arch-chroot", &chroot_args).unwrap_or(1)
    } else {
        let mut root_args = vec!["--root", chroot.as_str()];
        root_args.extend(pacman_refs.iter().copied());
        run_priv("pacman", &root_args).unwrap_or(1)
    };

    if command_exists("arch-chroot") && code == 0 {
        let _ = run_priv("arch-chroot", &[&chroot, "mkinitcpio", "-P"]);
    }

    unmount_tree(&mnt);
    if code == 0 {
        Ok(())
    } else {
        Err("pacman update failed in the new deployment".into())
    }
}

fn bind_mount(src: &Path, dst: &Path) -> Result<(), String> {
    ensure_dir(dst).map_err(|e| e.to_string())?;
    let src_s = src.to_string_lossy().into_owned();
    let dst_s = dst.to_string_lossy().into_owned();
    let code = run_priv("mount", &["--bind", &src_s, &dst_s]).unwrap_or(1);
    if code == 0 {
        Ok(())
    } else {
        Err(format!("mount --bind {src_s} {dst_s} failed"))
    }
}

fn unmount_tree(mnt: &Path) {
    let mnt_s = mnt.to_string_lossy().into_owned();
    let _ = run_priv("umount", &["-R", &mnt_s]);
}

fn set_readonly(rootfs: &Path) -> Result<(), String> {
    if prefix().is_some() {
        write_string(&rootfs.join(".dankos-deployment"), "readonly\n")
            .map_err(|e| e.to_string())?;
        if command_exists("btrfs") {
            let path = rootfs.to_string_lossy().into_owned();
            let _ = run_priv("btrfs", &["property", "set", "-ts", &path, "ro", "true"]);
        }
        return Ok(());
    }
    let path = rootfs.to_string_lossy().into_owned();
    let code = run_priv("btrfs", &["property", "set", "-ts", &path, "ro", "true"]).unwrap_or(1);
    if code == 0 {
        Ok(())
    } else {
        Err("failed to mark deployment read-only".into())
    }
}

fn stage_boot_files(id: &str, rootfs: &Path) -> Result<(), String> {
    let boot = rooted("/boot");
    let dest = boot.join("arkdep").join(id);
    ensure_dir(&dest).map_err(|e| e.to_string())?;

    let kernel_src = find_kernel(rootfs).or_else(|| find_kernel(&rooted("/")));
    if let Some(kernel) = kernel_src {
        fs::copy(&kernel, dest.join("vmlinuz")).map_err(|e| e.to_string())?;
    } else if boot.join("vmlinuz-linux").is_file() {
        fs::copy(boot.join("vmlinuz-linux"), dest.join("vmlinuz")).map_err(|e| e.to_string())?;
    } else if prefix().is_some() {
        write_string(&dest.join("vmlinuz"), "kernel\n").map_err(|e| e.to_string())?;
    } else {
        return Err("unable to stage deployment kernel".into());
    }

    let initrd_candidates = [
        boot.join("initramfs-linux.img"),
        boot.join("initramfs-linux-cachyos.img"),
        rootfs.join("boot/initramfs-linux.img"),
    ];
    let mut staged = false;
    for candidate in initrd_candidates {
        if candidate.is_file() {
            fs::copy(&candidate, dest.join("initramfs.img")).map_err(|e| e.to_string())?;
            staged = true;
            break;
        }
    }
    if !staged {
        if prefix().is_some() {
            write_string(&dest.join("initramfs.img"), "initramfs\n").map_err(|e| e.to_string())?;
        } else {
            return Err("unable to stage deployment initramfs".into());
        }
    }
    Ok(())
}

fn find_kernel(root: &Path) -> Option<PathBuf> {
    let modules = root.join("usr/lib/modules");
    let entries = fs::read_dir(modules).ok()?;
    for entry in entries.flatten() {
        let vmlinuz = entry.path().join("vmlinuz");
        if vmlinuz.is_file() {
            return Some(vmlinuz);
        }
    }
    None
}

fn save_pacman_db_for_current(cfg: &UpdateConfig) -> Result<(), String> {
    let deployments = list_deployments(cfg);
    if let Some(current) = deployments.first() {
        let dep_dir = rooted_deployments(cfg).join(current);
        if !dep_dir.join("pacman-db").exists() {
            save_pacman_db(&dep_dir)?;
        }
    }
    Ok(())
}

fn save_pacman_db(dep_dir: &Path) -> Result<(), String> {
    let src = rooted("/var/lib/pacman");
    let dst = dep_dir.join("pacman-db");
    if !src.exists() {
        if prefix().is_some() {
            ensure_dir(&dst).map_err(|e| e.to_string())?;
            return Ok(());
        }
        return Ok(());
    }
    if dst.exists() {
        fs::remove_dir_all(&dst).map_err(|e| e.to_string())?;
    }
    copy_dir(&src, &dst)
}

fn restore_pacman_db(dep_dir: &Path) -> Result<(), String> {
    let src = dep_dir.join("pacman-db");
    if !src.exists() {
        return Ok(());
    }
    let dst = rooted("/var/lib/pacman");
    if dst.exists() {
        fs::remove_dir_all(&dst).map_err(|e| e.to_string())?;
    }
    copy_dir(&src, &dst)
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    ensure_dir(dst).map_err(|e| e.to_string())?;
    let entries = fs::read_dir(src).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn write_active_and_sync(cfg: &UpdateConfig, id: &str) -> Result<(), String> {
    write_active_deployment(id)?;
    sync_limine()?;
    let _ = cfg;
    Ok(())
}

pub fn rollback_immutable(cfg: &UpdateConfig, target: Option<&str>, dry_run: bool) -> i32 {
    let deps = list_deployments(cfg);
    if dry_run {
        println!("[dry-run] Promote the previous or named deployment and resync Limine");
        return 0;
    }
    if deps.len() < 2 && target.is_none() {
        crate::progress::fail("DANKOS-UPD-ROLLBACK", "No previous system is available");
        eprintln!("error: fewer than 2 deployments found; nothing to roll back to.");
        return 1;
    }
    crate::progress::step("restore", "Finding the last restore point");
    let chosen = if let Some(id) = target {
        id.to_string()
    } else {
        select_rollback_target(&deps, active_deployment().as_deref())
    };
    let exists_and_restored = with_live_deployments_dir(cfg, |dir| {
        let dep_dir = dir.join(&chosen);
        if !dep_dir.join("rootfs").is_dir() && prefix().is_none() {
            return Err(format!("deployment '{chosen}' not found"));
        }
        restore_pacman_db(&dep_dir)
    });
    crate::progress::step("restore", "Restoring the previous system");
    if let Err(err) = exists_and_restored {
        crate::progress::fail(
            "DANKOS-UPD-ROLLBACK",
            "Could not restore the previous system",
        );
        eprintln!("error: {err}");
        return 1;
    }
    if let Err(err) = write_active_deployment(&chosen) {
        eprintln!("error: {err}");
        return 1;
    }
    if let Err(err) = sync_limine() {
        eprintln!("error: {err}");
        return 1;
    }
    let _ = UpdateState {
        pre_snapshot: chosen.clone(),
        reboot_required: true,
        last_result: "rolled-back".into(),
    }
    .save();
    crate::progress::step("boot", "Preparing the next boot");
    println!("Rollback staged for '{chosen}'. Reboot to boot into it.");
    0
}

pub fn print_immutable_status(cfg: &UpdateConfig) {
    println!("=== DankOS Immutable Updater Status ===");
    println!("  Edition            : Immutable");
    println!(
        "  Image stream       : {}",
        if cfg.image_stream_ready() {
            cfg.image_stream_url.as_str()
        } else {
            "off (Arch repo deployments)"
        }
    );
    println!(
        "  DankOS repo        : {}",
        if cfg.dankos_repo_ready() {
            cfg.dankos_repo_url.as_str()
        } else {
            "off"
        }
    );
    println!(
        "  Arkdep CLI         : {}",
        if command_exists("arkdep") {
            "installed"
        } else {
            "not installed"
        }
    );
    let (_, opts, _) = run_capture("findmnt", &["-n", "-o", "OPTIONS", "/"]);
    println!("  Root mount options : {}", opts.trim());
    let (_, timer, _) = run_capture(
        "systemctl",
        &[
            "--user",
            "is-enabled",
            "dankos-immutable-update-check.timer",
        ],
    );
    println!("  Auto-update timer  : {}", timer.trim());
    let deps = list_deployments(cfg);
    println!("  Deployments ({}) :", deps.len());
    if deps.is_empty() {
        println!("    (none staged yet)");
    } else {
        for (i, dep) in deps.iter().enumerate() {
            if i == 0 {
                println!("    * {dep} (active)");
            } else {
                println!("    - {dep} (rollback)");
            }
        }
    }
}

fn sync_limine() -> Result<(), String> {
    let hook = rooted("/usr/local/bin/dankos-arkdep-limine-sync");
    if hook.is_file() {
        let hook_s = hook.to_string_lossy().into_owned();
        let code = if prefix().is_some() {
            run_inherit(&hook_s, &[]).unwrap_or(1)
        } else {
            run_priv(&hook_s, &[]).unwrap_or(1)
        };
        if code == 0 {
            return Ok(());
        }
        return Err("dankos-arkdep-limine-sync failed".into());
    }
    if prefix().is_some() {
        let boot = rooted("/boot");
        ensure_dir(&boot).map_err(|e| e.to_string())?;
        write_string(&boot.join("limine.conf"), "synced\n").map_err(|e| e.to_string())?;
        return Ok(());
    }
    Err("dankos-arkdep-limine-sync is missing".into())
}

fn prune_deployments(cfg: &UpdateConfig) {
    let mut deps = list_deployments(cfg);
    if deps.len() <= cfg.keep_deployments {
        return;
    }
    let extra: Vec<String> = deps.drain(cfg.keep_deployments..).collect();
    for dep in extra {
        if dep == "dankos-initial" {
            continue;
        }
        let path = rooted_deployments(cfg).join(&dep);
        let rootfs = path.join("rootfs");
        if rootfs.exists() && command_exists("btrfs") && prefix().is_none() {
            let rootfs_s = rootfs.to_string_lossy().into_owned();
            let _ = run_priv(
                "btrfs",
                &["property", "set", "-ts", &rootfs_s, "ro", "false"],
            );
            let _ = run_priv("btrfs", &["subvolume", "delete", &rootfs_s]);
        }
        let _ = fs::remove_dir_all(path);
        let boot = rooted("/boot/arkdep").join(&dep);
        let _ = fs::remove_dir_all(boot);
    }
}

fn active_pointer_path() -> PathBuf {
    rooted("/arkdep/active")
}

fn read_active_deployment() -> Option<String> {
    for path in ["/boot/dankos/active", "/arkdep/active"] {
        if let Some(s) = crate::sys::read_to_string(&rooted(path)) {
            let trimmed = s.trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn write_active_deployment(id: &str) -> Result<(), String> {
    write_string(&rooted("/boot/dankos/active"), &format!("{id}\n")).map_err(|e| e.to_string())?;
    let _ = write_string(&active_pointer_path(), &format!("{id}\n"));
    Ok(())
}

fn with_live_deployments_dir<T>(cfg: &UpdateConfig, f: impl FnOnce(&Path) -> T) -> T {
    let local = rooted_deployments(cfg);
    if prefix().is_some() {
        return f(&local);
    }
    let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    if !cmdline.contains("/arkdep/deployments/") {
        return f(&local);
    }
    let (_, src, _) = run_capture("findmnt", &["-n", "-o", "SOURCE", "/"]);
    let dev = src
        .trim()
        .split('[')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if dev.is_empty() {
        return f(&local);
    }
    let mnt = PathBuf::from("/run/dankos-sysroot");
    let _ = ensure_dir(&mnt);
    let mnt_s = mnt.to_string_lossy().into_owned();
    let mounted = run_priv("mount", &["-o", "subvol=/@", &dev, &mnt_s]).unwrap_or(1) == 0;
    let res = if mounted {
        let rel = cfg
            .deployments_dir
            .strip_prefix("/")
            .unwrap_or(&cfg.deployments_dir);
        f(&mnt.join(rel))
    } else {
        f(&local)
    };
    if mounted {
        let _ = run_priv("umount", &[&mnt_s]);
    }
    res
}

fn list_deployments(cfg: &UpdateConfig) -> Vec<String> {
    with_live_deployments_dir(cfg, list_deployments_in)
}

fn list_deployments_in(dir: &Path) -> Vec<String> {
    let mut entries: Vec<(u64, String)> = Vec::new();
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    for entry in read.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        entries.push((mtime, name));
    }
    entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut names: Vec<String> = entries.into_iter().map(|(_, name)| name).collect();
    if let Some(active) = read_active_deployment() {
        if let Some(idx) = names.iter().position(|name| name == &active) {
            let chosen = names.remove(idx);
            names.insert(0, chosen);
        }
    }
    names
}

fn rooted_deployments(cfg: &UpdateConfig) -> PathBuf {
    let raw = cfg.deployments_dir.to_string_lossy();
    if raw.starts_with('/') {
        rooted(&raw)
    } else {
        cfg.deployments_dir.clone()
    }
}

fn current_root_source() -> String {
    let (_, stdout, _) = run_capture("findmnt", &["-n", "-o", "SOURCE", "/"]);
    let source = stdout.trim();
    if source.is_empty() {
        "/".to_string()
    } else {
        source.split('[').next().unwrap_or(source).to_string()
    }
}

fn new_deployment_id() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("dankos-{secs}")
}

pub fn active_deployment() -> Option<String> {
    read_active_deployment()
}

pub fn select_rollback_target(deps: &[String], active: Option<&str>) -> String {
    if let Some(cur) = active {
        if let Some(idx) = deps.iter().position(|d| d == cur) {
            if idx + 1 < deps.len() {
                return deps[idx + 1].clone();
            }
            if let Some(other) = deps.iter().find(|d| d.as_str() != cur) {
                return other.clone();
            }
        }
    }
    deps.get(1)
        .or_else(|| deps.first())
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
mod rollback_tests {
    use super::*;

    #[test]
    fn rollback_steps_backward_through_deployments_and_wraps() {
        let deps = vec!["dep-3".into(), "dep-2".into(), "dep-1".into()];
        assert_eq!(select_rollback_target(&deps, Some("dep-3")), "dep-2");
        assert_eq!(select_rollback_target(&deps, Some("dep-2")), "dep-1");
        assert_eq!(select_rollback_target(&deps, Some("dep-1")), "dep-3");
        assert_eq!(select_rollback_target(&deps, None), "dep-2");
    }
}
