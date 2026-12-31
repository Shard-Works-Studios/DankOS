use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppStreamApp {
    pub id: String,
    pub pkgname: Option<String>,
    pub name: String,
    pub summary: String,
    pub icon: Option<String>,
    pub categories: Vec<String>,
}

pub fn catalog_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/usr/share/swcatalog/xml"),
        PathBuf::from("/usr/share/app-info/xmls"),
        PathBuf::from("/var/lib/swcatalog/xml"),
        PathBuf::from("/var/lib/flatpak/appstream/flathub/x86_64/active"),
    ]
}

pub fn icon_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/usr/share/swcatalog/icons"),
        PathBuf::from("/usr/share/app-info/icons"),
        PathBuf::from("/var/lib/swcatalog/icons"),
        PathBuf::from("/usr/share/icons/hicolor/64x64/apps"),
        PathBuf::from("/usr/share/icons/hicolor/128x128/apps"),
        PathBuf::from("/usr/share/pixmaps"),
    ]
}

fn text_between<'a>(hay: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = hay.find(open)? + open.len();
    let end = hay[start..].find(close)? + start;
    Some(hay[start..end].trim())
}

fn attr_or_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let idx = block.find(&open)?;
    let rest = &block[idx..];
    if let Some(cached) = text_between(rest, ">", &format!("</{tag}>")) {
        if !cached.is_empty() && !cached.starts_with('<') {
            return Some(decode(cached));
        }
    }
    None
}

fn decode(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
}

fn parse_component(block: &str) -> Option<AppStreamApp> {
    let id = attr_or_text(block, "id")?;
    let name = attr_or_text(block, "name").unwrap_or_else(|| id.clone());
    let summary = attr_or_text(block, "summary").unwrap_or_default();
    let pkgname = attr_or_text(block, "pkgname");
    let icon = parse_icon(block);
    let mut categories = Vec::new();
    if let Some(cats) = text_between(block, "<categories>", "</categories>") {
        for part in cats.split("<category>") {
            if let Some(cat) = part.split("</category>").next() {
                let cat = cat.trim();
                if !cat.is_empty() && !cat.contains('<') {
                    categories.push(cat.to_string());
                }
            }
        }
    }
    Some(AppStreamApp {
        id,
        pkgname,
        name,
        summary,
        icon,
        categories,
    })
}

fn parse_icon(block: &str) -> Option<String> {
    let mut search = block;
    while let Some(idx) = search.find("<icon") {
        let rest = &search[idx..];
        let end = rest.find("</icon>")?;
        let tag = &rest[..end];
        let value = tag.split('>').nth(1).unwrap_or("").trim();
        if !value.is_empty() {
            if tag.contains("cached") || tag.contains("stock") || tag.contains("remote") {
                return Some(decode(value));
            }
            if !value.contains('/') {
                return Some(decode(value));
            }
            return Some(decode(value));
        }
        search = &rest[end + 7..];
    }
    None
}

pub fn parse_catalog_xml(xml: &str) -> Vec<AppStreamApp> {
    let mut apps = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<component") {
        rest = &rest[start..];
        let Some(end) = rest.find("</component>") else {
            break;
        };
        let block = &rest[..end];
        if let Some(app) = parse_component(block) {
            apps.push(app);
        }
        rest = &rest[end + 12..];
    }
    apps
}

pub fn load_catalog() -> Vec<AppStreamApp> {
    let mut apps = Vec::new();
    for dir in catalog_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let xml_path = if path.is_dir() {
                path.join("appstream.xml")
            } else {
                path
            };
            if xml_path.extension().and_then(|e| e.to_str()) != Some("xml")
                && xml_path.file_name().and_then(|n| n.to_str()) != Some("appstream.xml")
            {
                continue;
            }
            if let Ok(xml) = fs::read_to_string(&xml_path) {
                apps.extend(parse_catalog_xml(&xml));
            }
        }
    }
    apps
}

pub fn index_by_pkg(apps: &[AppStreamApp]) -> HashMap<String, AppStreamApp> {
    let mut map = HashMap::new();
    for app in apps {
        map.entry(app.id.to_ascii_lowercase())
            .or_insert_with(|| app.clone());
        if let Some(pkg) = &app.pkgname {
            map.entry(pkg.to_ascii_lowercase())
                .or_insert_with(|| app.clone());
        }
        let stem = app
            .id
            .rsplit('.')
            .next()
            .unwrap_or(&app.id)
            .to_ascii_lowercase();
        map.entry(stem).or_insert_with(|| app.clone());
    }
    map
}

pub fn resolve_icon_path(icon: &str) -> Option<PathBuf> {
    let candidate = Path::new(icon);
    if candidate.is_file() {
        return Some(candidate.to_path_buf());
    }
    let names = [
        icon.to_string(),
        format!("{icon}.png"),
        format!("{icon}.svg"),
    ];
    for dir in icon_dirs() {
        if !dir.exists() {
            continue;
        }
        for name in &names {
            let direct = dir.join(name);
            if direct.is_file() {
                return Some(direct);
            }
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    for name in &names {
                        let nested = path.join(name);
                        if nested.is_file() {
                            return Some(nested);
                        }
                        for size in ["64x64", "128x128", "48x48"] {
                            let sized = path.join(size).join(name);
                            if sized.is_file() {
                                return Some(sized);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn category_label(categories: &[String], fallback: &str) -> String {
    for cat in categories {
        match cat.as_str() {
            "Game" | "ArcadeGame" | "ActionGame" => return "Gaming".to_string(),
            "AudioVideo" | "Audio" | "Video" => return "Audio and video".to_string(),
            "Graphics" | "2DGraphics" | "3DGraphics" => return "Creative".to_string(),
            "Development" | "IDE" => return "Development".to_string(),
            "Network" | "WebBrowser" => return "Internet".to_string(),
            "Office" => return "Office".to_string(),
            "System" | "Settings" => return "System".to_string(),
            _ => {}
        }
    }
    fallback.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_appstream_component_icon_and_pkgname() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.blender.Blender.desktop</id>
            <pkgname>blender</pkgname>
            <name>Blender</name>
            <summary>3D creation suite</summary>
            <icon type="cached">blender.png</icon>
            <categories>
              <category>Graphics</category>
              <category>3DGraphics</category>
            </categories>
          </component>
        </components>
        "#;
        let apps = parse_catalog_xml(xml);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].pkgname.as_deref(), Some("blender"));
        assert_eq!(apps[0].icon.as_deref(), Some("blender.png"));
        assert_eq!(category_label(&apps[0].categories, "Apps"), "Creative");
        let index = index_by_pkg(&apps);
        assert!(index.contains_key("blender"));
    }
}
