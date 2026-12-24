use crate::appimage;
use crate::aur;
use crate::desktop;
use crate::edition::Edition;
use crate::flatpak;
use crate::model::{
    curated_catalog, ActionResult, AvailableApp, InstalledApp, PackageSource, SourceFilter,
};
use crate::pacman;
use std::collections::HashSet;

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
            .collect();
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

    (results, warning)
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
