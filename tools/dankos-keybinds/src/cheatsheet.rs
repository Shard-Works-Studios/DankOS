use crate::defaults::Defaults;
use crate::kconfig::{Ini, ShortcutLine};
use crate::migrate::tiling_enabled;
use crate::stamp::Stamp;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SheetRow {
    pub keys: String,
    pub label: String,
    pub group: String,
    pub action: String,
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sheet {
    pub tiling: bool,
    pub version: u32,
    pub rows: Vec<SheetRow>,
    pub conflicts: Vec<String>,
}

pub fn build_sheet(defaults: &Defaults, shortcuts: &Ini, kwinrc: &Ini, stamp: &Stamp) -> Sheet {
    let tiling = tiling_enabled(kwinrc, stamp, defaults);
    let mut rows = Vec::new();
    for bind in defaults.binds_for_layer(tiling) {
        if bind.keys == "none" {
            continue;
        }
        let current = shortcuts
            .get(&bind.group, &bind.action)
            .map(ShortcutLine::parse);
        let (keys, custom) = match current {
            Some(line) if !line.active.is_empty() && line.active != "none" => {
                let custom = !crate::kconfig::keys_equal(&line.active, &bind.keys);
                (display_keys(&line.active), custom)
            }
            Some(_) => continue,
            None => (display_keys(&bind.keys), false),
        };
        rows.push(SheetRow {
            keys,
            label: bind.label.clone(),
            group: bind.group.clone(),
            action: bind.action.clone(),
            custom,
        });
    }
    Sheet {
        tiling,
        version: defaults.version,
        rows,
        conflicts: stamp.conflicts.clone(),
    }
}

pub fn display_keys(keys: &str) -> String {
    keys.split('\t')
        .map(|k| k.replace("Meta", "Super"))
        .collect::<Vec<_>>()
        .join("  or  ")
}

pub fn render_text(sheet: &Sheet) -> String {
    let mut out = String::from("DankOS shortcuts\n");
    out.push_str(&format!(
        "Tiling layer: {}\n\n",
        if sheet.tiling { "on" } else { "off" }
    ));
    for row in &sheet.rows {
        let mark = if row.custom { " *" } else { "" };
        out.push_str(&format!("{:<28} {}{}\n", row.keys, row.label, mark));
    }
    if !sheet.conflicts.is_empty() {
        out.push_str("\nConflicts kept from your shortcuts:\n");
        for c in &sheet.conflicts {
            out.push_str(&format!("  {c}\n"));
        }
    }
    out
}
