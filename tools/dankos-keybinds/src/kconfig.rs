use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    pub groups: BTreeMap<String, BTreeMap<String, String>>,
    pub order: Vec<String>,
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut ini = Ini::default();
        let mut current = String::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                current = line[1..line.len() - 1].to_string();
                if !ini.groups.contains_key(&current) {
                    ini.order.push(current.clone());
                    ini.groups.insert(current.clone(), BTreeMap::new());
                }
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if current.is_empty() {
                    continue;
                }
                ini.groups
                    .entry(current.clone())
                    .or_default()
                    .insert(k.to_string(), v.to_string());
            }
        }
        ini
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err),
        }
    }

    pub fn get(&self, group: &str, key: &str) -> Option<&str> {
        self.groups
            .get(group)
            .and_then(|g| g.get(key))
            .map(String::as_str)
    }

    pub fn set(&mut self, group: &str, key: &str, value: &str) {
        if !self.groups.contains_key(group) {
            self.order.push(group.to_string());
            self.groups.insert(group.to_string(), BTreeMap::new());
        }
        self.groups
            .get_mut(group)
            .expect("group inserted")
            .insert(key.to_string(), value.to_string());
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        let mut seen = std::collections::BTreeSet::new();
        for name in self.order.iter().chain(self.groups.keys()) {
            if !seen.insert(name.clone()) {
                continue;
            }
            let Some(entries) = self.groups.get(name) else {
                continue;
            };
            if !out.is_empty() {
                out.push('\n');
            }
            out.push('[');
            out.push_str(name);
            out.push_str("]\n");
            for (k, v) in entries {
                out.push_str(k);
                out.push('=');
                out.push_str(v);
                out.push('\n');
            }
        }
        out
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.render())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutLine {
    pub active: String,
    pub default: String,
    pub label: String,
}

impl ShortcutLine {
    pub fn parse(value: &str) -> Self {
        let mut parts = value.splitn(3, ',');
        let active = parts.next().unwrap_or("").to_string();
        let default = parts.next().unwrap_or("").to_string();
        let label = parts.next().unwrap_or("").to_string();
        Self {
            active,
            default,
            label,
        }
    }

    pub fn render(&self) -> String {
        format!("{},{},{}", self.active, self.default, self.label)
    }
}

pub fn split_keys(keys: &str) -> Vec<String> {
    keys.split('\t')
        .map(str::trim)
        .filter(|k| !k.is_empty() && *k != "none")
        .map(ToOwned::to_owned)
        .collect()
}

pub fn join_keys(keys: &[String]) -> String {
    if keys.is_empty() {
        "none".to_string()
    } else {
        keys.join("\t")
    }
}

pub fn normalize_key(key: &str) -> String {
    let key = key.trim();
    if key.is_empty() || key.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let mut mods = Vec::new();
    let mut base = String::new();
    for part in key.split('+') {
        let p = part.trim();
        match p.to_ascii_lowercase().as_str() {
            "meta" | "super" | "mod4" => mods.push("Meta"),
            "ctrl" | "control" => mods.push("Ctrl"),
            "alt" => mods.push("Alt"),
            "shift" => mods.push("Shift"),
            _ => base = p.to_string(),
        }
    }
    mods.sort_by_key(|m| match *m {
        "Meta" => 0,
        "Ctrl" => 1,
        "Alt" => 2,
        "Shift" => 3,
        _ => 4,
    });
    mods.dedup();
    if base.is_empty() {
        mods.join("+")
    } else if mods.is_empty() {
        base
    } else {
        format!("{}+{}", mods.join("+"), base)
    }
}

pub fn normalize_keys(keys: &str) -> Vec<String> {
    let mut out: Vec<String> = split_keys(keys).iter().map(|k| normalize_key(k)).collect();
    out.sort();
    out.dedup();
    out
}

pub fn keys_equal(a: &str, b: &str) -> bool {
    normalize_keys(a) == normalize_keys(b)
}

pub fn active_of(value: Option<&str>) -> String {
    match value {
        Some(v) => ShortcutLine::parse(v).active,
        None => String::new(),
    }
}
