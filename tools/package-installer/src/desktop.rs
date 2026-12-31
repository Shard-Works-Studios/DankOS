use crate::model::{ActionResult, InstalledApp, PackageSource};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub comment: Option<String>,
    pub exec: Option<String>,
    pub icon: Option<String>,
    pub categories: Vec<String>,
    pub no_display: bool,
    pub is_dankos_appimage: bool,
    pub appimage_path: Option<String>,
    pub appimage_icon: Option<String>,
}

pub fn parse_desktop_entry(id: &str, contents: &str) -> Option<DesktopEntry> {
    let mut in_desktop_entry = false;
    let mut entry_type = String::new();
    let mut name = None;
    let mut comment = None;
    let mut exec = None;
    let mut icon = None;
    let mut categories = Vec::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut is_dankos_appimage = false;
    let mut appimage_path = None;
    let mut appimage_icon = None;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "Type" => entry_type = value.to_string(),
            "Name" => name = Some(value.to_string()),
            "Comment" | "GenericName" => {
                if (comment.is_none() || key == "Comment") && !value.is_empty() {
                    comment = Some(value.to_string());
                }
            }
            "Exec" => exec = Some(value.to_string()),
            "Icon" => icon = Some(value.to_string()),
            "Categories" => {
                categories = value
                    .split(';')
                    .filter(|c| !c.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "NoDisplay" => no_display = value.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = value.eq_ignore_ascii_case("true"),
            "X-DankOS-AppImage" => is_dankos_appimage = value.eq_ignore_ascii_case("true"),
            "X-DankOS-AppImage-Path" => appimage_path = Some(value.to_string()),
            "X-DankOS-AppImage-Icon" => appimage_icon = Some(value.to_string()),
            _ => {}
        }
    }

    if hidden || (!entry_type.is_empty() && entry_type != "Application") {
        return None;
    }

    let name = name?;
    if name.is_empty() {
        return None;
    }

    Some(DesktopEntry {
        id: id.to_string(),
        name,
        comment,
        exec,
        icon,
        categories,
        no_display,
        is_dankos_appimage,
        appimage_path,
        appimage_icon,
    })
}

pub fn scan_desktop_entries_in(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut entries = Vec::new();
    for dir in dirs {
        let Ok(read_dir) = fs::read_dir(dir) else {
            continue;
        };
        for item in read_dir.flatten() {
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(contents) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some(entry) = parse_desktop_entry(stem, &contents) {
                entries.push(entry);
            }
        }
    }
    entries
}

pub fn default_desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Ok(home) = env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    dirs
}

pub fn scan_desktop_entries() -> Vec<DesktopEntry> {
    scan_desktop_entries_in(&default_desktop_dirs())
}

pub fn clean_exec_tokens(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;

    for ch in exec.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => escaped = true,
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
        .into_iter()
        .filter(|tok| {
            !matches!(
                tok.as_str(),
                "%f" | "%F"
                    | "%u"
                    | "%U"
                    | "%d"
                    | "%D"
                    | "%n"
                    | "%N"
                    | "%i"
                    | "%c"
                    | "%k"
                    | "%v"
                    | "%m"
            )
        })
        .collect()
}

pub fn primary_binary_name(exec: &str) -> Option<String> {
    let tokens = clean_exec_tokens(exec);
    for token in tokens {
        if token == "env" || token.contains('=') {
            continue;
        }
        let name = Path::new(&token)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&token);
        if !name.is_empty() {
            return Some(name.to_ascii_lowercase());
        }
    }
    None
}

pub fn launch_app(app: &InstalledApp) -> ActionResult {
    match app.source {
        PackageSource::Flatpak => crate::flatpak::launch(&app.id),
        PackageSource::AppImage => {
            if let Some(ref path) = app.exec_command {
                crate::appimage::launch_appimage(Path::new(path))
            } else {
                ActionResult::err(
                    format!("Cannot open {}", app.name),
                    "No AppImage executable path found.",
                )
            }
        }
        PackageSource::Arch | PackageSource::Aur => {
            if let Some(ref exec) = app.exec_command {
                let tokens = clean_exec_tokens(exec);
                if let Some((program, args)) = tokens.split_first() {
                    let spawned = Command::new(program)
                        .args(args)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn();
                    return match spawned {
                        Ok(_) => ActionResult::ok(format!("Launched {}", app.name), String::new()),
                        Err(err) => ActionResult::err(
                            format!("Failed to launch {}", app.name),
                            err.to_string(),
                        ),
                    };
                }
            }
            if let Some(ref desktop_id) = app.desktop_id {
                let spawned = Command::new("gtk-launch")
                    .arg(desktop_id)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
                return match spawned {
                    Ok(_) => ActionResult::ok(format!("Launched {}", app.name), String::new()),
                    Err(err) => {
                        ActionResult::err(format!("Failed to launch {}", app.name), err.to_string())
                    }
                };
            }
            ActionResult::err(
                format!("No launcher command for {}", app.name),
                "This package does not provide a desktop entry or executable command.",
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_entry_cleanly() {
        let sample = "[Desktop Entry]\nType=Application\nName=Blender\nComment=3D modeling and rendering suite\nExec=/usr/bin/blender %f\nIcon=blender\nCategories=Graphics;3DGraphics;\n";
        let entry = parse_desktop_entry("blender", sample).expect("entry");
        assert_eq!(entry.name, "Blender");
        assert_eq!(
            entry.comment.as_deref(),
            Some("3D modeling and rendering suite")
        );
        assert_eq!(entry.exec.as_deref(), Some("/usr/bin/blender %f"));
        assert!(!entry.no_display);
    }

    #[test]
    fn cleans_exec_field_codes_and_quotes() {
        let tokens = clean_exec_tokens("env FOO=1 \"/usr/bin/heroic\" --no-sandbox %U");
        assert_eq!(
            tokens,
            vec!["env", "FOO=1", "/usr/bin/heroic", "--no-sandbox"]
        );
        assert_eq!(
            primary_binary_name("env FOO=1 \"/usr/bin/heroic\" %U").as_deref(),
            Some("heroic")
        );
    }
}
