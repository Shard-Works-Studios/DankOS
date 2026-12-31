use crate::edition::Edition;
use crate::model::{curated_description, ActionResult, AvailableApp, PackageSource};
use crate::pacman::{install_local_package, validate_package_name};
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct AurSearchResponse {
    #[serde(default)]
    results: Vec<AurPackage>,
}

#[derive(Debug, Deserialize)]
struct AurPackage {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "Description")]
    description: Option<String>,
    #[serde(rename = "NumVotes", default)]
    num_votes: u64,
}

pub fn url_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => {
                encoded.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    encoded
}

pub fn parse_aur_rpc_json(
    body: &str,
    installed_ids: &HashSet<String>,
) -> Result<Vec<AvailableApp>, String> {
    let parsed: AurSearchResponse =
        serde_json::from_str(body).map_err(|e| format!("AUR JSON parse error: {e}"))?;
    let mut results = parsed.results;
    results.sort_by_key(|a| std::cmp::Reverse(a.num_votes));
    let apps = results
        .into_iter()
        .filter(|pkg| !pkg.name.is_empty())
        .take(50)
        .map(|pkg| {
            let description = curated_description(&pkg.name)
                .map(str::to_string)
                .or_else(|| pkg.description.filter(|d| !d.trim().is_empty()))
                .unwrap_or_else(|| "Community package from the Arch User Repository.".to_string());
            let installed = installed_ids.contains(&pkg.name);
            AvailableApp {
                id: pkg.name.clone(),
                name: pkg.name,
                version: pkg.version,
                description,
                source: PackageSource::Aur,
                installed,
                votes: Some(pkg.num_votes),
                icon: None,
                category: "Apps".to_string(),
            }
        })
        .collect();
    Ok(apps)
}

pub fn search(query: &str, installed_ids: &HashSet<String>) -> Result<Vec<AvailableApp>, String> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let url = format!(
        "https://aur.archlinux.org/rpc/v5/search/{}",
        url_encode(trimmed)
    );
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "8",
            "-A",
            "dankos-package-installer/0.1",
            &url,
        ])
        .output()
        .map_err(|e| format!("AUR search unavailable (curl error: {e})"))?;
    if !output.status.success() {
        return Err("AUR search unavailable offline or timed out.".to_string());
    }
    parse_aur_rpc_json(&String::from_utf8_lossy(&output.stdout), installed_ids)
}

fn command_exists(program: &str) -> bool {
    Command::new("which")
        .arg(program)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn install(pkg: &str, edition: Edition) -> ActionResult {
    if !edition.allows_install(PackageSource::Aur) {
        return ActionResult::err(
            "Immutable edition blocks AUR installs",
            "On DankOS Immutable, install apps via Flatpak or AppImage.",
        );
    }
    if !validate_package_name(pkg) {
        return ActionResult::err(
            format!("Invalid AUR package name: {pkg}"),
            "Package name failed safety validation.",
        );
    }

    if command_exists("paru") {
        let out = Command::new("paru")
            .args(["-S", "--noconfirm", "--skipreview", "--", pkg])
            .output();
        return match out {
            Ok(o) if o.status.success() => ActionResult::ok(
                format!("Installed {pkg} via paru"),
                String::from_utf8_lossy(&o.stdout).trim(),
            ),
            Ok(o) => ActionResult::err(
                format!("paru failed to install {pkg}"),
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                )
                .trim(),
            ),
            Err(e) => ActionResult::err(format!("Failed to launch paru for {pkg}"), e.to_string()),
        };
    }

    if command_exists("yay") {
        let out = Command::new("yay")
            .args(["-S", "--noconfirm", "--", pkg])
            .output();
        return match out {
            Ok(o) if o.status.success() => ActionResult::ok(
                format!("Installed {pkg} via yay"),
                String::from_utf8_lossy(&o.stdout).trim(),
            ),
            Ok(o) => ActionResult::err(
                format!("yay failed to install {pkg}"),
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                )
                .trim(),
            ),
            Err(e) => ActionResult::err(format!("Failed to launch yay for {pkg}"), e.to_string()),
        };
    }

    let build_dir = PathBuf::from(format!("/tmp/dankos-aur-{}-{}", pkg, std::process::id()));
    let _ = fs::remove_dir_all(&build_dir);
    let repo_url = format!("https://aur.archlinux.org/{pkg}.git");
    let clone = Command::new("git")
        .args(["clone", "--depth", "1", &repo_url])
        .arg(&build_dir)
        .output();
    match clone {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let _ = fs::remove_dir_all(&build_dir);
            return ActionResult::err(
                format!("Failed to clone AUR repo for {pkg}"),
                String::from_utf8_lossy(&o.stderr).trim(),
            );
        }
        Err(e) => {
            return ActionResult::err(
                format!("git is required to build {pkg} from AUR"),
                e.to_string(),
            );
        }
    }

    let build = Command::new("makepkg")
        .args(["-s", "--noconfirm"])
        .current_dir(&build_dir)
        .output();
    match build {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            let _ = fs::remove_dir_all(&build_dir);
            return ActionResult::err(
                format!("makepkg failed for {pkg}"),
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                )
                .trim(),
            );
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&build_dir);
            return ActionResult::err(format!("Failed to run makepkg for {pkg}"), e.to_string());
        }
    }

    let built_pkg = fs::read_dir(&build_dir).ok().and_then(|entries| {
        entries.flatten().find_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".pkg.tar.zst")
                || name.ends_with(".pkg.tar.xz")
                || name.ends_with(".pkg.tar.gz")
            {
                Some(entry.path())
            } else {
                None
            }
        })
    });

    let result = match built_pkg {
        Some(pkg_path) => install_local_package(&pkg_path.to_string_lossy(), edition),
        None => ActionResult::err(
            format!("No built package archive found for {pkg}"),
            "makepkg finished without producing a .pkg.tar.* archive.",
        ),
    };
    let _ = fs::remove_dir_all(&build_dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_aur_query_safely() {
        assert_eq!(url_encode("heroic games"), "heroic%20games");
        assert_eq!(url_encode("openbnet-git"), "openbnet-git");
    }

    #[test]
    fn parses_aur_rpc_v5_sorted_by_votes() {
        let json = r#"{
            "resultcount": 2,
            "results": [
                {"Name": "small-pkg", "Version": "0.1-1", "Description": "Small tool", "NumVotes": 5},
                {"Name": "heroic-games-launcher-bin", "Version": "2.22.4-1", "Description": "HGL", "NumVotes": 298}
            ]
        }"#;
        let mut installed = HashSet::new();
        installed.insert("heroic-games-launcher-bin".to_string());
        let apps = parse_aur_rpc_json(json, &installed).expect("parsed");
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "heroic-games-launcher-bin");
        assert!(apps[0].installed);
        assert_eq!(apps[0].votes, Some(298));
        assert_eq!(apps[1].id, "small-pkg");
    }
}
