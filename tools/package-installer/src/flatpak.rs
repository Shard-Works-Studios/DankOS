use crate::model::{curated_description, ActionResult, AvailableApp, InstalledApp, PackageSource};
use std::collections::HashSet;
use std::process::{Command, Stdio};

pub fn validate_app_id(app_id: &str) -> bool {
    if app_id.is_empty() || app_id.len() > 255 || app_id.starts_with('-') {
        return false;
    }
    app_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn parse_flatpak_list(stdout: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols.first().map(|s| s.trim()).unwrap_or("");
        if id.is_empty() {
            continue;
        }
        let name = cols
            .get(1)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        let version = cols.get(2).map(|s| s.trim()).unwrap_or("").to_string();
        let raw_desc = cols.get(3).map(|s| s.trim()).unwrap_or("");
        let description = curated_description(id)
            .map(str::to_string)
            .or_else(|| {
                if raw_desc.is_empty() {
                    None
                } else {
                    Some(raw_desc.to_string())
                }
            })
            .unwrap_or_else(|| "Sandboxed Flatpak desktop application from Flathub.".to_string());

        apps.push(InstalledApp {
            id: id.to_string(),
            name: name.to_string(),
            version,
            description,
            source: PackageSource::Flatpak,
            exec_command: Some(format!("flatpak run {id}")),
            desktop_id: Some(id.to_string()),
            removable: true,
            immutable_notice: None,
            icon: None,
            category: "Apps".to_string(),
        });
    }
    apps
}

pub fn parse_flatpak_search(stdout: &str, installed_ids: &HashSet<String>) -> Vec<AvailableApp> {
    let mut apps = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() || line.starts_with("No matches found") {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols.first().map(|s| s.trim()).unwrap_or("");
        if id.is_empty() || !id.contains('.') {
            continue;
        }
        let name = cols
            .get(1)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        let version = cols.get(2).map(|s| s.trim()).unwrap_or("").to_string();
        let raw_desc = cols.get(3).map(|s| s.trim()).unwrap_or("");
        let description = curated_description(id)
            .map(str::to_string)
            .or_else(|| {
                if raw_desc.is_empty() {
                    None
                } else {
                    Some(raw_desc.to_string())
                }
            })
            .unwrap_or_else(|| "Sandboxed Flatpak desktop application from Flathub.".to_string());

        apps.push(AvailableApp {
            id: id.to_string(),
            name: name.to_string(),
            version,
            description,
            source: PackageSource::Flatpak,
            installed: installed_ids.contains(id),
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        });
    }
    apps
}

pub fn list_installed() -> Vec<InstalledApp> {
    let Ok(output) = Command::new("flatpak")
        .args([
            "list",
            "--app",
            "--columns=application,name,version,description",
        ])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_flatpak_list(&String::from_utf8_lossy(&output.stdout))
}

pub fn search(query: &str, installed_ids: &HashSet<String>) -> Vec<AvailableApp> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(output) = Command::new("flatpak")
        .args([
            "search",
            "--columns=application,name,version,description",
            trimmed,
        ])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_flatpak_search(&String::from_utf8_lossy(&output.stdout), installed_ids)
}

pub fn install(app_id: &str) -> ActionResult {
    if !validate_app_id(app_id) {
        return ActionResult::err(
            format!("Invalid Flatpak ID: {app_id}"),
            "Application ID failed safety validation.",
        );
    }
    let out = Command::new("flatpak")
        .args(["install", "-y", "flathub", app_id])
        .output();
    match out {
        Ok(o) if o.status.success() => ActionResult::ok(
            format!("Installed Flatpak {app_id}"),
            String::from_utf8_lossy(&o.stdout).trim(),
        ),
        Ok(o) => ActionResult::err(
            format!("Failed to install Flatpak {app_id}"),
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
            .trim(),
        ),
        Err(e) => ActionResult::err(
            format!("flatpak command failed for {app_id}"),
            e.to_string(),
        ),
    }
}

pub fn remove(app_id: &str) -> ActionResult {
    if !validate_app_id(app_id) {
        return ActionResult::err(
            format!("Invalid Flatpak ID: {app_id}"),
            "Application ID failed safety validation.",
        );
    }
    let out = Command::new("flatpak")
        .args(["uninstall", "-y", app_id])
        .output();
    match out {
        Ok(o) if o.status.success() => ActionResult::ok(
            format!("Removed Flatpak {app_id}"),
            String::from_utf8_lossy(&o.stdout).trim(),
        ),
        Ok(o) => ActionResult::err(
            format!("Failed to remove Flatpak {app_id}"),
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
            .trim(),
        ),
        Err(e) => ActionResult::err(
            format!("flatpak uninstall failed for {app_id}"),
            e.to_string(),
        ),
    }
}

pub fn launch(app_id: &str) -> ActionResult {
    if !validate_app_id(app_id) {
        return ActionResult::err(
            format!("Invalid Flatpak ID: {app_id}"),
            "Application ID failed safety validation.",
        );
    }
    match Command::new("flatpak")
        .args(["run", app_id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => ActionResult::ok(format!("Launched {app_id}"), String::new()),
        Err(e) => ActionResult::err(format!("Failed to launch {app_id}"), e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flatpak_list_and_search() {
        let list_out = "com.vysp3r.ProtonPlus\tProtonPlus\t0.5.1\tManage compatibility tools\n";
        let installed = parse_flatpak_list(list_out);
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].id, "com.vysp3r.ProtonPlus");
        assert_eq!(installed[0].name, "ProtonPlus");
        assert!(installed[0].removable);

        let mut ids = HashSet::new();
        ids.insert("com.vysp3r.ProtonPlus".to_string());
        let search_out = "com.vysp3r.ProtonPlus\tProtonPlus\t0.5.1\tManage compatibility tools\ncom.usebottles.bottles\tBottles\t51.20\tRun Windows software\n";
        let avail = parse_flatpak_search(search_out, &ids);
        assert_eq!(avail.len(), 2);
        assert!(avail[0].installed);
        assert!(!avail[1].installed);
    }

    #[test]
    fn validates_flatpak_ids() {
        assert!(validate_app_id("com.heroicgameslauncher.hgl"));
        assert!(!validate_app_id("-y"));
        assert!(!validate_app_id("bad id; rm -rf /"));
    }
}
