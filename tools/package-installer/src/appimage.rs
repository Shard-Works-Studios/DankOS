use crate::desktop::{parse_desktop_entry, DesktopEntry};
use crate::model::{curated_description, ActionResult, InstalledApp, PackageSource};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn slugify(raw: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "appimage-app".to_string()
    } else {
        trimmed
    }
}

pub fn has_libfuse2() -> bool {
    [
        "/usr/lib/libfuse.so.2",
        "/usr/lib64/libfuse.so.2",
        "/lib/x86_64-linux-gnu/libfuse.so.2",
        "/usr/lib/x86_64-linux-gnu/libfuse.so.2",
    ]
    .iter()
    .any(|p| Path::new(p).exists())
}

pub fn default_apps_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join("Applications")
}

pub fn default_desktop_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/share/applications")
}

pub fn default_icons_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/share/icons/dankos-appimages")
}

struct ExtractedMeta {
    name: Option<String>,
    comment: Option<String>,
    categories: Option<String>,
    icon_path: Option<PathBuf>,
}

fn try_extract_metadata(appimage_path: &Path, slug: &str, icons_dir: &Path) -> ExtractedMeta {
    let temp_dir = PathBuf::from(format!(
        "/tmp/dankos-appimage-extract-{}-{}",
        slug,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    if fs::create_dir_all(&temp_dir).is_err() {
        return ExtractedMeta {
            name: None,
            comment: None,
            categories: None,
            icon_path: None,
        };
    }

    let _ = Command::new(appimage_path)
        .arg("--appimage-extract")
        .current_dir(&temp_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let squashfs_root = temp_dir.join("squashfs-root");
    let mut meta = ExtractedMeta {
        name: None,
        comment: None,
        categories: None,
        icon_path: None,
    };

    if let Ok(entries) = fs::read_dir(&squashfs_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
                if let Ok(contents) = fs::read_to_string(&path) {
                    if let Some(parsed) = parse_desktop_entry(slug, &contents) {
                        meta.name = Some(parsed.name);
                        meta.comment = parsed.comment;
                        if !parsed.categories.is_empty() {
                            meta.categories = Some(format!("{};", parsed.categories.join(";")));
                        }
                    }
                }
            }
            if meta.icon_path.is_none() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_ascii_lowercase().as_str(), "png" | "svg")
                        && path.is_file()
                        && fs::create_dir_all(icons_dir).is_ok()
                    {
                        let dest_icon = icons_dir.join(format!("{slug}.{ext}"));
                        if fs::copy(&path, &dest_icon).is_ok() {
                            meta.icon_path = Some(dest_icon);
                        }
                    }
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&temp_dir);
    meta
}

pub fn install_appimage_in(
    source_path: &Path,
    apps_dir: &Path,
    desktop_dir: &Path,
    icons_dir: &Path,
) -> ActionResult {
    if !source_path.exists() || !source_path.is_file() {
        return ActionResult::err(
            "AppImage file not found",
            format!("File does not exist: {}", source_path.display()),
        );
    }

    if let Err(e) = fs::create_dir_all(apps_dir) {
        return ActionResult::err("Failed to create Applications folder", e.to_string());
    }
    if let Err(e) = fs::create_dir_all(desktop_dir) {
        return ActionResult::err("Failed to create applications menu folder", e.to_string());
    }

    let raw_stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("appimage");
    let slug = slugify(raw_stem);
    let dest_appimage = apps_dir.join(format!("{slug}.AppImage"));

    if source_path != dest_appimage {
        if let Err(e) = fs::copy(source_path, &dest_appimage) {
            return ActionResult::err("Failed to copy AppImage", e.to_string());
        }
    }

    if let Ok(metadata) = fs::metadata(&dest_appimage) {
        let mut perms = metadata.permissions();
        perms.set_mode(0o755);
        if let Err(e) = fs::set_permissions(&dest_appimage, perms) {
            return ActionResult::err("Failed to make AppImage executable", e.to_string());
        }
    }

    let extracted = try_extract_metadata(&dest_appimage, &slug, icons_dir);
    let display_name = extracted
        .name
        .unwrap_or_else(|| raw_stem.replace(['-', '_'], " ").trim().to_string());
    let description = curated_description(&slug)
        .map(str::to_string)
        .or(extracted.comment)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Portable Linux AppImage application ({display_name})."));
    let categories = extracted
        .categories
        .unwrap_or_else(|| "Utility;".to_string());
    let icon_value = extracted
        .icon_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "application-x-executable".to_string());
    let icon_meta_line = extracted
        .icon_path
        .as_ref()
        .map(|p| format!("X-DankOS-AppImage-Icon={}\n", p.display()))
        .unwrap_or_default();

    let exec_line = if has_libfuse2() {
        format!("\"{}\"", dest_appimage.display())
    } else {
        format!(
            "env APPIMAGE_EXTRACT_AND_RUN=1 \"{}\"",
            dest_appimage.display()
        )
    };

    let desktop_contents = format!(
        "[Desktop Entry]\nType=Application\nName={display_name}\nComment={description}\nExec={exec_line}\nIcon={icon_value}\nTerminal=false\nCategories={categories}\nX-DankOS-AppImage=true\nX-DankOS-AppImage-Path={}\n{icon_meta_line}",
        dest_appimage.display()
    );

    let desktop_file = desktop_dir.join(format!("dankos-appimage-{slug}.desktop"));
    if let Err(e) = fs::write(&desktop_file, desktop_contents) {
        return ActionResult::err("Failed to write menu entry", e.to_string());
    }

    ActionResult::ok(
        format!("Integrated AppImage {display_name}"),
        format!(
            "Installed to {} and added menu entry {}",
            dest_appimage.display(),
            desktop_file.display()
        ),
    )
}

pub fn install_appimage(source_path: &Path) -> ActionResult {
    install_appimage_in(
        source_path,
        &default_apps_dir(),
        &default_desktop_dir(),
        &default_icons_dir(),
    )
}

pub fn list_installed_in(apps_dir: &Path, desktop_dir: &Path) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    if let Ok(entries) = fs::read_dir(desktop_dir) {
        for item in entries.flatten() {
            let path = item.path();
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !file_name.starts_with("dankos-appimage-") || !file_name.ends_with(".desktop") {
                continue;
            }
            let Ok(contents) = fs::read_to_string(&path) else {
                continue;
            };
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let slug = stem.strip_prefix("dankos-appimage-").unwrap_or(stem);
            if let Some(entry) = parse_desktop_entry(stem, &contents) {
                let app_path = entry.appimage_path.clone().unwrap_or_else(|| {
                    apps_dir
                        .join(format!("{slug}.AppImage"))
                        .to_string_lossy()
                        .to_string()
                });
                seen_paths.insert(app_path.clone());
                apps.push(installed_from_desktop(slug, &entry, app_path));
            }
        }
    }

    if let Ok(entries) = fs::read_dir(apps_dir) {
        for item in entries.flatten() {
            let path = item.path();
            let is_appimage = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("appimage"))
                .unwrap_or(false);
            if !is_appimage || !path.is_file() {
                continue;
            }
            let path_str = path.to_string_lossy().to_string();
            if seen_paths.contains(&path_str) {
                continue;
            }
            let raw_stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("appimage");
            let slug = slugify(raw_stem);
            apps.push(InstalledApp {
                id: slug.clone(),
                name: raw_stem.replace(['-', '_'], " "),
                version: "AppImage".to_string(),
                description: curated_description(&slug)
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        "Portable Linux AppImage stored in ~/Applications.".to_string()
                    }),
                source: PackageSource::AppImage,
                exec_command: Some(path_str),
                desktop_id: None,
                removable: true,
                immutable_notice: None,
                icon: None,
                category: "Apps".to_string(),
            });
        }
    }

    apps
}

fn installed_from_desktop(slug: &str, entry: &DesktopEntry, app_path: String) -> InstalledApp {
    InstalledApp {
        id: slug.to_string(),
        name: entry.name.clone(),
        version: "AppImage".to_string(),
        description: entry
            .comment
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Portable Linux AppImage application.".to_string()),
        source: PackageSource::AppImage,
        exec_command: Some(app_path),
        desktop_id: Some(entry.id.clone()),
        removable: true,
        immutable_notice: None,
        icon: None,
        category: "Apps".to_string(),
    }
}

pub fn list_installed() -> Vec<InstalledApp> {
    list_installed_in(&default_apps_dir(), &default_desktop_dir())
}

pub fn remove_appimage_in(
    slug: &str,
    apps_dir: &Path,
    desktop_dir: &Path,
    icons_dir: &Path,
) -> ActionResult {
    let clean_slug = slugify(slug);
    let desktop_file = desktop_dir.join(format!("dankos-appimage-{clean_slug}.desktop"));
    let mut app_path = apps_dir.join(format!("{clean_slug}.AppImage"));
    let mut icon_path: Option<PathBuf> = None;

    if let Ok(contents) = fs::read_to_string(&desktop_file) {
        if let Some(entry) = parse_desktop_entry(&clean_slug, &contents) {
            if let Some(p) = entry.appimage_path {
                app_path = PathBuf::from(p);
            }
            if let Some(i) = entry.appimage_icon {
                icon_path = Some(PathBuf::from(i));
            }
        }
    }

    let mut removed_any = false;
    if desktop_file.exists() {
        if let Err(e) = fs::remove_file(&desktop_file) {
            return ActionResult::err("Failed to remove AppImage menu entry", e.to_string());
        }
        removed_any = true;
    }
    if app_path.exists() {
        if let Err(e) = fs::remove_file(&app_path) {
            return ActionResult::err("Failed to remove AppImage binary", e.to_string());
        }
        removed_any = true;
    }
    if let Some(icon) = icon_path {
        if icon.starts_with(icons_dir) && icon.exists() {
            let _ = fs::remove_file(icon);
        }
    }

    if removed_any {
        ActionResult::ok(
            format!("Removed AppImage {clean_slug}"),
            "Removed AppImage file and menu shortcut.",
        )
    } else {
        ActionResult::err(
            format!("AppImage {clean_slug} not found"),
            "No matching AppImage or menu entry was found.",
        )
    }
}

pub fn remove_appimage(slug: &str) -> ActionResult {
    remove_appimage_in(
        slug,
        &default_apps_dir(),
        &default_desktop_dir(),
        &default_icons_dir(),
    )
}

pub fn launch_appimage(path: &Path) -> ActionResult {
    if !path.exists() {
        return ActionResult::err(
            "AppImage file missing",
            format!("File not found: {}", path.display()),
        );
    }
    let mut cmd = Command::new(path);
    if !has_libfuse2() {
        cmd.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    match cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => ActionResult::ok(
            format!(
                "Launched {}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
            String::new(),
        ),
        Err(e) => ActionResult::err("Failed to launch AppImage", e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_lists_and_removes_appimage_end_to_end() {
        let root = PathBuf::from(format!("/tmp/dankos-appimage-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let src_file = root.join("Sample-Tool_v2.AppImage");
        let apps_dir = root.join("Applications");
        let desktop_dir = root.join("desktop");
        let icons_dir = root.join("icons");

        fs::create_dir_all(&root).expect("root");
        fs::write(&src_file, b"#!/usr/bin/env sh\nexit 0\n").expect("write");

        let install_res = install_appimage_in(&src_file, &apps_dir, &desktop_dir, &icons_dir);
        assert!(install_res.success, "{}", install_res.output);

        let dest_bin = apps_dir.join("sample-tool-v2.AppImage");
        assert!(dest_bin.exists());
        let mode = fs::metadata(&dest_bin).expect("meta").permissions().mode();
        assert_eq!(mode & 0o111, 0o111);

        let listed = list_installed_in(&apps_dir, &desktop_dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "sample-tool-v2");
        assert_eq!(listed[0].source, PackageSource::AppImage);
        assert!(!listed[0].description.is_empty());

        let rem_res = remove_appimage_in("sample-tool-v2", &apps_dir, &desktop_dir, &icons_dir);
        assert!(rem_res.success, "{}", rem_res.output);
        assert!(!dest_bin.exists());
        assert!(list_installed_in(&apps_dir, &desktop_dir).is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
