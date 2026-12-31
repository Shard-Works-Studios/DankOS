use crate::desktop::{primary_binary_name, DesktopEntry};
use crate::edition::Edition;
use crate::model::{curated_description, ActionResult, AvailableApp, InstalledApp, PackageSource};
use std::collections::{HashMap, HashSet};
use std::process::Command;

pub const PKG_HELPER_PATH: &str = "/usr/local/bin/dankos-pkg-helper";

pub fn validate_package_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 128 || name.starts_with('-') {
        return false;
    }
    name.bytes().all(|b| {
        b.is_ascii_lowercase()
            || b.is_ascii_digit()
            || matches!(b, b'@' | b'.' | b'_' | b'+' | b'-')
    })
}

pub fn parse_pacman_q(stdout: &str) -> Vec<(String, String)> {
    let mut pkgs = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
            pkgs.push((name.to_string(), version.to_string()));
        }
    }
    pkgs
}

pub fn parse_pacman_qi(stdout: &str) -> HashMap<String, (String, String)> {
    let mut map = HashMap::new();
    let mut current_name: Option<String> = None;
    let mut current_version = String::new();
    let mut current_desc = String::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            if let Some(name) = current_name.take() {
                map.insert(
                    name,
                    (
                        std::mem::take(&mut current_version),
                        std::mem::take(&mut current_desc),
                    ),
                );
            }
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            let value = value.trim();
            match key {
                "Name" => current_name = Some(value.to_string()),
                "Version" => current_version = value.to_string(),
                "Description" => current_desc = value.to_string(),
                _ => {}
            }
        }
    }
    if let Some(name) = current_name.take() {
        map.insert(name, (current_version, current_desc));
    }
    map
}

pub fn parse_pacman_ss(stdout: &str, installed_ids: &HashSet<String>) -> Vec<AvailableApp> {
    let mut apps = Vec::new();
    let lines: Vec<&str> = stdout.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let header = lines[i];
        if !header.starts_with(' ') && header.contains('/') {
            let mut parts = header.split_whitespace();
            if let Some(repo_pkg) = parts.next() {
                let version = parts.next().unwrap_or("").to_string();
                let is_installed = header.contains("[installed");
                if let Some((_repo, pkg_name)) = repo_pkg.split_once('/') {
                    let raw_desc = if i + 1 < lines.len() && lines[i + 1].starts_with(' ') {
                        i += 1;
                        lines[i].trim().to_string()
                    } else {
                        String::new()
                    };
                    let description = curated_description(pkg_name)
                        .map(str::to_string)
                        .filter(|s| !s.is_empty())
                        .or({
                            if raw_desc.is_empty() {
                                None
                            } else {
                                Some(raw_desc)
                            }
                        })
                        .unwrap_or_else(|| "Official Arch Linux package.".to_string());
                    apps.push(AvailableApp {
                        id: pkg_name.to_string(),
                        name: pkg_name.to_string(),
                        version,
                        description,
                        source: PackageSource::Arch,
                        installed: is_installed || installed_ids.contains(pkg_name),
                        votes: None,
                        icon: None,
                        category: "Apps".to_string(),
                    });
                }
            }
        }
        i += 1;
    }
    apps
}

pub fn list_installed(edition: Edition, desktop_entries: &[DesktopEntry]) -> Vec<InstalledApp> {
    let explicit_out = Command::new("pacman").args(["-Qe"]).output();
    let foreign_out = Command::new("pacman").args(["-Qm"]).output();
    let info_out = Command::new("pacman").args(["-Qi"]).output();

    let foreign_set: HashSet<String> = match foreign_out {
        Ok(out) if out.status.success() => parse_pacman_q(&String::from_utf8_lossy(&out.stdout))
            .into_iter()
            .map(|(name, _)| name)
            .collect(),
        _ => HashSet::new(),
    };

    let info_map: HashMap<String, (String, String)> = match info_out {
        Ok(out) if out.status.success() => parse_pacman_qi(&String::from_utf8_lossy(&out.stdout)),
        _ => HashMap::new(),
    };

    let mut desktop_by_key: HashMap<String, &DesktopEntry> = HashMap::new();
    for entry in desktop_entries {
        if entry.no_display || entry.is_dankos_appimage {
            continue;
        }
        desktop_by_key.insert(entry.id.to_ascii_lowercase(), entry);
        if let Some(ref exec) = entry.exec {
            if let Some(bin) = primary_binary_name(exec) {
                desktop_by_key.entry(bin).or_insert(entry);
            }
        }
    }

    let explicit_pkgs = match explicit_out {
        Ok(out) if out.status.success() => parse_pacman_q(&String::from_utf8_lossy(&out.stdout)),
        _ => return Vec::new(),
    };

    let mut apps = Vec::new();
    for (pkg_name, version) in explicit_pkgs {
        let source = if foreign_set.contains(&pkg_name) {
            PackageSource::Aur
        } else {
            PackageSource::Arch
        };
        let lookup_key = pkg_name
            .trim_end_matches("-bin")
            .trim_end_matches("-git")
            .to_ascii_lowercase();
        let matched_desktop = desktop_by_key
            .get(&pkg_name.to_ascii_lowercase())
            .or_else(|| desktop_by_key.get(&lookup_key))
            .copied();

        let (info_ver, info_desc) = info_map
            .get(&pkg_name)
            .cloned()
            .unwrap_or_else(|| (version.clone(), String::new()));

        let display_name = matched_desktop
            .map(|d| d.name.clone())
            .unwrap_or_else(|| pkg_name.clone());

        let description = curated_description(&pkg_name)
            .map(str::to_string)
            .or_else(|| matched_desktop.and_then(|d| d.comment.clone()))
            .filter(|s| !s.is_empty())
            .or({
                if info_desc.is_empty() {
                    None
                } else {
                    Some(info_desc)
                }
            })
            .unwrap_or_else(|| match source {
                PackageSource::Aur => {
                    "Community package built from the Arch User Repository.".to_string()
                }
                _ => "Official Arch Linux system package.".to_string(),
            });

        let removable = edition.allows_remove(source);
        let immutable_notice = if !removable {
            Some("Included in DankOS image".to_string())
        } else {
            None
        };

        apps.push(InstalledApp {
            id: pkg_name,
            name: display_name,
            version: if info_ver.is_empty() {
                version
            } else {
                info_ver
            },
            description,
            source,
            exec_command: matched_desktop.and_then(|d| d.exec.clone()),
            desktop_id: matched_desktop.map(|d| d.id.clone()),
            removable,
            immutable_notice,
            icon: matched_desktop.and_then(|d| d.icon.clone()),
            category: "Apps".to_string(),
        });
    }

    apps
}

pub fn search(query: &str, installed_ids: &HashSet<String>) -> Vec<AvailableApp> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(output) = Command::new("pacman").args(["-Ss", "--", trimmed]).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_pacman_ss(&String::from_utf8_lossy(&output.stdout), installed_ids)
}

pub fn install(pkg: &str, edition: Edition) -> ActionResult {
    if !edition.allows_install(PackageSource::Arch) {
        return ActionResult::err(
            "Immutable edition blocks pacman installs",
            "On DankOS Immutable, install apps via Flatpak or AppImage to keep the atomic system image clean.",
        );
    }
    if !validate_package_name(pkg) {
        return ActionResult::err(
            format!("Invalid package name: {pkg}"),
            "Package name failed safety validation.",
        );
    }
    run_helper(
        &["install", pkg],
        &format!("Installed {pkg}"),
        &format!("Failed to install {pkg}"),
    )
}

pub fn remove(pkg: &str, edition: Edition) -> ActionResult {
    if !edition.allows_remove(PackageSource::Arch) {
        return ActionResult::err(
            "Immutable edition blocks pacman removal",
            "System packages are part of the read-only DankOS image.",
        );
    }
    if !validate_package_name(pkg) {
        return ActionResult::err(
            format!("Invalid package name: {pkg}"),
            "Package name failed safety validation.",
        );
    }
    run_helper(
        &["remove", pkg],
        &format!("Removed {pkg}"),
        &format!("Failed to remove {pkg}"),
    )
}

pub fn install_local_package(pkg_file: &str, edition: Edition) -> ActionResult {
    if !edition.allows_install(PackageSource::Aur) {
        return ActionResult::err(
            "Immutable edition blocks local pacman installs",
            "On DankOS Immutable, install apps via Flatpak or AppImage.",
        );
    }
    run_helper(
        &["install-local", pkg_file],
        &format!("Installed local package {pkg_file}"),
        &format!("Failed to install local package {pkg_file}"),
    )
}

pub fn run_helper_public(args: &[&str], ok_msg: &str, err_msg: &str) -> ActionResult {
    run_helper(args, ok_msg, err_msg)
}

fn run_helper(args: &[&str], ok_msg: &str, err_msg: &str) -> ActionResult {
    let result = Command::new("pkexec")
        .arg(PKG_HELPER_PATH)
        .args(args)
        .output();
    match result {
        Ok(out) => {
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if out.status.success() {
                ActionResult::ok(ok_msg, combined.trim())
            } else {
                ActionResult::err(err_msg, combined.trim())
            }
        }
        Err(err) => ActionResult::err(err_msg, err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_package_names_strictly() {
        assert!(validate_package_name("lutris"));
        assert!(validate_package_name("heroic-games-launcher-bin"));
        assert!(validate_package_name("lib32-mesa"));
        assert!(!validate_package_name(""));
        assert!(!validate_package_name("-S"));
        assert!(!validate_package_name("foo;rm -rf /"));
        assert!(!validate_package_name("UpperCase"));
    }

    #[test]
    fn parses_pacman_ss_output() {
        let sample = "extra/goverlay 2.1.1-1 [installed]\n    Graphical UI to help manage overlays\nextra/protontricks 1.15.2-1\n    Simple wrapper for Winetricks in Proton\n";
        let apps = parse_pacman_ss(sample, &HashSet::new());
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "goverlay");
        assert!(apps[0].installed);
        assert_eq!(apps[1].id, "protontricks");
        assert!(!apps[1].installed);
        assert!(!apps[1].description.is_empty());
    }

    #[test]
    fn parses_pacman_qi_blocks() {
        let sample = "Name            : blender\nVersion         : 17:4.3.2-1\nDescription     : A fully integrated 3D graphics creation suite\n\nName            : lutris\nVersion         : 0.5.23-2\nDescription     : Open Gaming Platform\n";
        let map = parse_pacman_qi(sample);
        assert_eq!(map.len(), 2);
        assert_eq!(
            map.get("blender"),
            Some(&(
                "17:4.3.2-1".to_string(),
                "A fully integrated 3D graphics creation suite".to_string()
            ))
        );
    }

    #[test]
    fn immutable_blocks_pacman_writes() {
        let res = install("lutris", Edition::Immutable);
        assert!(!res.success);
        let rem = remove("lutris", Edition::Immutable);
        assert!(!rem.success);
    }
}
