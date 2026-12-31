use serde_json::Value;
use std::fs;

pub fn load() -> Value {
    let candidates = [
        std::path::PathBuf::from("/usr/share/dankos/design/tokens.json"),
        std::path::PathBuf::from("shared/design/tokens.json"),
        std::path::PathBuf::from("../../shared/design/tokens.json"),
    ];
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(value) = serde_json::from_str(&text) {
                return value;
            }
        }
    }
    serde_json::json!({
        "color": {
            "bg.base": "#070708",
            "accent": "#3CC8D2"
        }
    })
}

pub fn color(name: &str) -> String {
    let value = load();
    value
        .get("color")
        .and_then(|colors| colors.get(name))
        .or_else(|| value.get(name))
        .and_then(|v| v.as_str())
        .unwrap_or("#F2F2F3")
        .to_string()
}
