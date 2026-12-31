use crate::appimage;
use crate::appstream;
use crate::aur;
use crate::desktop;
use crate::edition::Edition;
use crate::flatpak;
use crate::model::{
    curated_catalog, ActionResult, AvailableApp, InstalledApp, PackageSource, SourceFilter,
};
use crate::pacman;
use std::collections::HashSet;

fn enrich_available(apps: &mut [AvailableApp]) {
    let catalog = appstream::load_catalog();
    let index = appstream::index_by_pkg(&catalog);
    for app in apps.iter_mut() {
        if let Some(meta) = index.get(&app.id.to_ascii_lowercase()) {
            if app.name == app.id {
                app.name = meta.name.clone();
            }
            if (app.description.is_empty() || app.description.starts_with("Official Arch"))
                && !meta.summary.is_empty()
            {
                app.description = meta.summary.clone();
            }
            if let Some(icon) = &meta.icon {
                app.icon = appstream::resolve_icon_path(icon)
                    .map(|p| p.to_string_lossy().to_string())
                    .or_else(|| Some(icon.clone()));
            }
            app.category = appstream::category_label(&meta.categories, "Apps");
        } else if let Some(path) = appstream::resolve_icon_path(&app.id) {
            app.icon = Some(path.to_string_lossy().to_string());
        }
    }
}

fn enrich_installed(apps: &mut [InstalledApp]) {
    let catalog = appstream::load_catalog();
    let index = appstream::index_by_pkg(&catalog);
    for app in apps.iter_mut() {
        if let Some(meta) = index.get(&app.id.to_ascii_lowercase()) {
            if let Some(icon) = &meta.icon {
                app.icon = appstream::resolve_icon_path(icon)
                    .map(|p| p.to_string_lossy().to_string())
                    .or_else(|| Some(icon.clone()));
            }
            app.category = appstream::category_label(&meta.categories, "Apps");
        }
        if app.icon.is_none() {
            if let Some(icon) = &app.icon {
                let _ = icon;
            }
            if let Some(path) = app
                .desktop_id
                .as_ref()
                .and_then(|id| appstream::resolve_icon_path(id))
            {
                app.icon = Some(path.to_string_lossy().to_string());
            } else if let Some(path) = appstream::resolve_icon_path(&app.id) {
                app.icon = Some(path.to_string_lossy().to_string());
            }
        }
    }
}

pub fn load_installed(edition: Edition) -> Vec<InstalledApp> {
    let desktop_entries = desktop::scan_desktop_entries();
    let mut apps = Vec::new();
    apps.extend(appimage::list_installed());
    apps.extend(flatpak::list_installed());
    apps.extend(pacman::list_installed(edition, &desktop_entries));

    apps.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.source.cmp(&b.source))
    });
    enrich_installed(&mut apps);
    apps
}

pub fn search_available(
    query: &str,
    filter: SourceFilter,
    edition: Edition,
    installed: &[InstalledApp],
) -> (Vec<AvailableApp>, Option<String>) {
    let installed_ids: HashSet<String> = installed.iter().map(|a| a.id.clone()).collect();
    let trimmed = query.trim();

    if trimmed.is_empty() {
        let curated = curated_catalog()
            .into_iter()
            .filter(|app| edition.allows_install(app.source) && filter.matches(app.source))
            .map(|mut app| {
                app.installed = installed_ids.contains(&app.id);
                app
            })
            .collect::<Vec<_>>();
        let mut curated = curated;
        enrich_available(&mut curated);
        return (curated, None);
    }

    let mut results = Vec::new();
    let mut warning: Option<String> = None;

    if edition.allows_install(PackageSource::Arch) && filter.matches(PackageSource::Arch) {
        results.extend(pacman::search(trimmed, &installed_ids));
    }

    if edition.allows_install(PackageSource::Flatpak) && filter.matches(PackageSource::Flatpak) {
        results.extend(flatpak::search(trimmed, &installed_ids));
    }

    if edition.allows_install(PackageSource::Aur) && filter.matches(PackageSource::Aur) {
        match aur::search(trimmed, &installed_ids) {
            Ok(aur_apps) => results.extend(aur_apps),
            Err(err) => warning = Some(err),
        }
    }

    if results.is_empty() {
        let lower = trimmed.to_ascii_lowercase();
        let fallback: Vec<AvailableApp> = curated_catalog()
            .into_iter()
            .filter(|app| {
                edition.allows_install(app.source)
                    && filter.matches(app.source)
                    && (app.name.to_ascii_lowercase().contains(&lower)
                        || app.id.to_ascii_lowercase().contains(&lower)
                        || app.description.to_ascii_lowercase().contains(&lower))
            })
            .map(|mut app| {
                app.installed = installed_ids.contains(&app.id);
                app
            })
            .collect();
        results.extend(fallback);
    }

    enrich_available(&mut results);
    (results, warning)
}

pub fn list_dankos_repo(installed: &[InstalledApp]) -> Vec<AvailableApp> {
    let installed_ids: HashSet<String> = installed.iter().map(|a| a.id.clone()).collect();
    let Ok(output) = std::process::Command::new("pacman")
        .args(["-Sl", "dankos"])
        .output()
    else {
        return curated_catalog()
            .into_iter()
            .filter(|app| app.source == PackageSource::Arch)
            .collect();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let mut apps = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut parts = line.split_whitespace();
        let _repo = parts.next();
        let Some(name) = parts.next() else { continue };
        let version = parts.next().unwrap_or("").to_string();
        let installed_flag = line.contains("[installed");
        apps.push(AvailableApp {
            id: name.to_string(),
            name: name.to_string(),
            version,
            description: crate::model::curated_description(name)
                .unwrap_or("Package from the DankOS repository.")
                .to_string(),
            source: PackageSource::Arch,
            installed: installed_flag || installed_ids.contains(name),
            votes: None,
            icon: None,
            category: "DankOS".to_string(),
        });
    }
    enrich_available(&mut apps);
    apps
}

pub fn install_many(apps: &[AvailableApp], edition: Edition) -> ActionResult {
    let mut output = String::new();
    let mut ok = true;
    let arch: Vec<&AvailableApp> = apps
        .iter()
        .filter(|a| matches!(a.source, PackageSource::Arch | PackageSource::Aur) && !a.installed)
        .collect();
    if !arch.is_empty() && edition.allows_install(PackageSource::Arch) {
        let mut args = vec!["install"];
        let ids: Vec<&str> = arch.iter().map(|a| a.id.as_str()).collect();
        args.extend(ids);
        let result = pacman::run_helper_public(
            &args,
            "Installed selected packages",
            "Failed to install selected packages",
        );
        output.push_str(&result.output);
        ok &= result.success;
    }
    for app in apps
        .iter()
        .filter(|a| a.source == PackageSource::Flatpak && !a.installed)
    {
        let result = flatpak::install(&app.id);
        output.push_str(&result.summary);
        ok &= result.success;
    }
    if ok {
        ActionResult::ok("Installed selected apps", output)
    } else {
        ActionResult::err("Some installs failed", output)
    }
}

pub fn install_app(app: &AvailableApp, edition: Edition) -> ActionResult {
    match app.source {
        PackageSource::Arch => pacman::install(&app.id, edition),
        PackageSource::Aur => aur::install(&app.id, edition),
        PackageSource::Flatpak => flatpak::install(&app.id),
        PackageSource::AppImage => appimage::install_appimage(std::path::Path::new(&app.id)),
    }
}

pub fn remove_app(app: &InstalledApp, edition: Edition) -> ActionResult {
    match app.source {
        PackageSource::Arch | PackageSource::Aur => pacman::remove(&app.id, edition),
        PackageSource::Flatpak => flatpak::remove(&app.id),
        PackageSource::AppImage => appimage::remove_appimage(&app.id),
    }
}

pub fn open_app(app: &InstalledApp) -> ActionResult {
    desktop::launch_app(app)
}
