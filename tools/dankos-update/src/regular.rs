use crate::check::PendingUpdates;
use crate::config::UpdateConfig;
use crate::notify::notify_progress;
use crate::repo::pacman_config_path;
use crate::state::{os_update_needs_reboot, UpdateState};
use crate::sys::{
    command_exists, eprint_cmd_failure, is_root, prefix, run_capture, run_inherit, run_priv,
    run_priv_capture,
};

pub fn apply_regular(cfg: &UpdateConfig, pending: &PendingUpdates, dry_run: bool) -> i32 {
    if dry_run {
        println!("[dry-run] 1. Require a Snapper or Btrfs pre-update snapshot");
        println!("[dry-run] 2. Upgrade Arch packages with pacman -Syu");
        println!("[dry-run] 3. Upgrade AUR packages when paru or yay is installed");
        println!("[dry-run] 4. Upgrade Flatpak applications");
        println!("[dry-run] 5. Create the paired post-update snapshot and sync Limine");
        crate::sys::enable_grokbot(true);
        return 0;
    }

    if pending.total() == 0 {
        crate::sys::enable_grokbot(false);
        println!("DankOS is up to date (0 pending updates).");
        return 0;
    }

    crate::progress::step("snapshot", "Saving a restore point");
    let mut progress = notify_progress(None, "Creating pre-update snapshot…");
    let pre = match create_pre_snapshot() {
        Ok(id) => id,
        Err(err) => {
            crate::progress::fail("DANKOS-UPD-SNAPSHOT", "Could not save a restore point");
            eprintln!("error: refusing to update without a snapshot: {err}");
            notify_progress(progress.as_deref(), "Update aborted: snapshot failed");
            return 1;
        }
    };
    println!("Created pre-update snapshot {pre}");
    let _ = UpdateState {
        pre_snapshot: pre.clone(),
        reboot_required: false,
        last_result: "running".into(),
    }
    .save();

    crate::progress::step("packages", "Updating system packages");
    progress = notify_progress(progress.as_deref(), "Updating Arch packages…");
    if let Err(code) = upgrade_arch(cfg) {
        crate::progress::fail("DANKOS-UPD-PACMAN", "Package update failed");
        eprintln!("error: Arch package update failed");
        let _ = create_post_snapshot(&pre);
        let _ = UpdateState {
            pre_snapshot: pre,
            reboot_required: false,
            last_result: "failed".into(),
        }
        .save();
        notify_progress(progress.as_deref(), "Update failed during Arch packages");
        return code;
    }

    if pending.aur_count() > 0 || command_exists("paru") || command_exists("yay") {
        crate::progress::step("apps", "Updating extra applications");
        progress = notify_progress(progress.as_deref(), "Updating AUR packages…");
        if let Err(code) = upgrade_aur() {
            crate::progress::fail("DANKOS-UPD-AUR", "Extra application update failed");
            eprintln!("error: AUR update failed");
            let _ = create_post_snapshot(&pre);
            let _ = UpdateState {
                pre_snapshot: pre,
                reboot_required: false,
                last_result: "failed".into(),
            }
            .save();
            notify_progress(progress.as_deref(), "Update failed during AUR packages");
            return code;
        }
    }

    if command_exists("flatpak") {
        crate::progress::step("apps", "Updating apps");
        progress = notify_progress(progress.as_deref(), "Updating Flatpak applications…");
        let code = run_inherit("flatpak", &["update", "-y"]).unwrap_or(1);
        if code != 0 {
            crate::progress::fail("DANKOS-UPD-FLATPAK", "App update failed");
            eprintln!("error: Flatpak update failed with status {code}");
            let _ = UpdateState {
                pre_snapshot: pre,
                reboot_required: false,
                last_result: "failed".into(),
            }
            .save();
            notify_progress(progress.as_deref(), "Update failed during Flatpak");
            return 1;
        }
    }

    crate::progress::step("boot", "Preparing the next boot");
    progress = notify_progress(progress.as_deref(), "Creating post-update snapshot…");
    if let Err(err) = create_post_snapshot(&pre) {
        crate::progress::fail(
            "DANKOS-UPD-SNAPSHOT",
            "Could not save the finished restore point",
        );
        eprintln!("error: post-update snapshot failed: {err}");
        notify_progress(
            progress.as_deref(),
            "Update finished, but post snapshot failed",
        );
        return 1;
    }

    if command_exists("limine-snapper-sync") {
        progress = notify_progress(progress.as_deref(), "Syncing Limine boot entries…");
        let code = run_priv("limine-snapper-sync", &[]).unwrap_or(1);
        if code != 0 {
            eprintln!("warning: limine-snapper-sync exited with status {code}");
        }
    }

    crate::sys::enable_grokbot(false);
    let _ = crate::limine::pin_root_subvol("/@");
    let _ = crate::boot::arm("/@", &crate::limine::snapshot_subvol(&pre));
    let reboot_required = os_update_needs_reboot(pending, false);
    let _ = UpdateState {
        pre_snapshot: pre,
        reboot_required,
        last_result: "success".into(),
    }
    .save();
    notify_progress(progress.as_deref(), "DankOS update complete");
    if reboot_required {
        println!("DankOS update complete. Reboot to finish.");
    } else {
        println!("DankOS update complete.");
    }
    0
}

fn create_pre_snapshot() -> Result<String, String> {
    if command_exists("snapper") {
        let (code, stdout, stderr) = run_priv_capture(
            "snapper",
            &[
                "-c",
                "root",
                "create",
                "--type",
                "pre",
                "--cleanup-algorithm",
                "number",
                "--print-number",
                "--description",
                "dankos-update",
            ],
        );
        if code == 0 {
            let id = stdout.trim();
            if !id.is_empty() {
                return Ok(id.to_string());
            }
        }
        if prefix().is_none() {
            return Err(if stderr.trim().is_empty() {
                "snapper pre snapshot failed".into()
            } else {
                stderr.trim().to_string()
            });
        }
    }

    if command_exists("btrfs") {
        let snap_dir = crate::sys::rooted("/.snapshots/dankos-update-pre");
        let _ = std::fs::create_dir_all(snap_dir.parent().unwrap_or(snap_dir.as_path()));
        let target = snap_dir.to_string_lossy().into_owned();
        let root = crate::sys::rooted("/");
        let root_s = root.to_string_lossy().into_owned();
        let code =
            run_priv("btrfs", &["subvolume", "snapshot", "-r", &root_s, &target]).unwrap_or(1);
        if code == 0 {
            return Ok(target);
        }
    }

    Err("Snapper is not available and a Btrfs snapshot could not be created".into())
}

fn create_post_snapshot(pre: &str) -> Result<(), String> {
    if command_exists("snapper") && pre.chars().all(|c| c.is_ascii_digit()) {
        let (code, _, stderr) = run_priv_capture(
            "snapper",
            &[
                "-c",
                "root",
                "create",
                "--type",
                "post",
                "--pre-number",
                pre,
                "--cleanup-algorithm",
                "number",
                "--description",
                "dankos-update",
            ],
        );
        if code == 0 {
            return Ok(());
        }
        return Err(stderr);
    }
    if command_exists("btrfs") {
        let snap_dir = crate::sys::rooted("/.snapshots/dankos-update-post");
        let target = snap_dir.to_string_lossy().into_owned();
        let root = crate::sys::rooted("/");
        let root_s = root.to_string_lossy().into_owned();
        let code =
            run_priv("btrfs", &["subvolume", "snapshot", "-r", &root_s, &target]).unwrap_or(1);
        if code == 0 {
            return Ok(());
        }
    }
    Err("could not create post-update snapshot".into())
}

fn upgrade_arch(cfg: &UpdateConfig) -> Result<(), i32> {
    let mut args = vec!["-Syu".to_string(), "--noconfirm".to_string()];
    if let Some(conf) = pacman_config_path(cfg) {
        println!("Using optional DankOS repo {}", cfg.dankos_repo_url);
        args.insert(0, conf.to_string_lossy().into_owned());
        args.insert(0, "--config".to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = if is_root() || prefix().is_some() {
        run_inherit("pacman", &arg_refs).unwrap_or(1)
    } else {
        run_priv("pacman", &arg_refs).unwrap_or(1)
    };
    if code == 0 {
        Ok(())
    } else {
        Err(code)
    }
}

fn upgrade_aur() -> Result<(), i32> {
    if command_exists("paru") {
        let code = run_inherit("paru", &["-Sua", "--noconfirm"]).unwrap_or(1);
        return if code == 0 { Ok(()) } else { Err(code) };
    }
    if command_exists("yay") {
        let code = run_inherit("yay", &["-Sua", "--noconfirm"]).unwrap_or(1);
        return if code == 0 { Ok(()) } else { Err(code) };
    }
    Ok(())
}

pub fn rollback_regular(dry_run: bool) -> i32 {
    if dry_run {
        println!("[dry-run] Restore the pre-update Snapper snapshot and sync Limine");
        println!("[dry-run] Offer a reboot so the restored snapshot becomes the running system");
        return 0;
    }
    let pre = match resolve_pre_snapshot() {
        Some(id) => id,
        None => {
            crate::progress::fail("DANKOS-UPD-ROLLBACK", "No restore point is available");
            eprintln!("error: no pre-update snapshot found; nothing to roll back to.");
            return 1;
        }
    };
    crate::progress::step("restore", "Finding the last restore point");
    println!("Rolling back to pre-update snapshot {pre}…");
    crate::progress::step("restore", "Restoring the previous system");
    if command_exists("snapper") {
        let (code, _, stderr) = run_priv_capture("snapper", &["-c", "root", "rollback", &pre]);
        if code != 0 {
            eprint_cmd_failure("snapper", code, &stderr);
            return 1;
        }
    } else if command_exists("btrfs") {
        eprintln!("error: Snapper is required for one-command rollback on Regular.");
        return 1;
    } else {
        eprintln!("error: Snapper is not available on this system.");
        return 1;
    }
    if command_exists("limine-snapper-sync") {
        let code = run_priv("limine-snapper-sync", &[]).unwrap_or(1);
        if code != 0 {
            eprintln!("warning: limine-snapper-sync exited with status {code}");
        }
    }
    let subvol = crate::limine::snapshot_subvol(&pre);
    if let Err(err) = crate::limine::pin_root_subvol(&subvol) {
        eprintln!("error: {err}");
        return 1;
    }
    let _ = crate::boot::arm(&subvol, "/@");
    let _ = UpdateState {
        pre_snapshot: pre.clone(),
        reboot_required: true,
        last_result: "rolled-back".into(),
    }
    .save();
    crate::progress::step("boot", "Preparing the next boot");
    println!("Rollback staged for snapshot {pre}. Reboot to finish.");
    0
}

fn resolve_pre_snapshot() -> Option<String> {
    let state = UpdateState::load();
    if !state.pre_snapshot.is_empty() {
        return Some(state.pre_snapshot);
    }
    find_last_pre_snapshot()
}

fn find_last_pre_snapshot() -> Option<String> {
    if !command_exists("snapper") {
        return None;
    }
    let (code, stdout, _) = run_priv_capture("snapper", &["-c", "root", "list"]);
    if code != 0 {
        return None;
    }
    let mut found = None;
    for line in stdout.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains("dankos-update") || !lower.contains("pre") {
            continue;
        }
        if let Some(id) = line.split_whitespace().next() {
            if id.chars().all(|c| c.is_ascii_digit()) {
                found = Some(id.to_string());
            }
        }
    }
    found
}

pub fn print_regular_status() {
    println!("=== DankOS Updater Status ===");
    println!("  Edition            : Regular");
    println!(
        "  Snapper            : {}",
        if command_exists("snapper") {
            "installed"
        } else {
            "missing"
        }
    );
    println!(
        "  Limine snapper sync: {}",
        if command_exists("limine-snapper-sync") {
            "installed"
        } else {
            "missing"
        }
    );
    let (_, timer, _) = run_capture(
        "systemctl",
        &["--user", "is-enabled", "dankos-update-check.timer"],
    );
    println!("  Auto-update timer  : {}", timer.trim());
    let state = UpdateState::load();
    println!(
        "  Last result        : {}",
        if state.last_result.is_empty() {
            "none"
        } else {
            state.last_result.as_str()
        }
    );
    println!(
        "  Rollback snapshot  : {}",
        if state.pre_snapshot.is_empty() {
            "none"
        } else {
            state.pre_snapshot.as_str()
        }
    );
}
