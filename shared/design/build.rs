use serde_json::Value;
use std::env;
use std::fs;
use std::path::PathBuf;

fn hex_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).expect("hex color");
    (
        ((n >> 16) & 0xff) as u8,
        ((n >> 8) & 0xff) as u8,
        (n & 0xff) as u8,
    )
}

fn ident(key: &str) -> String {
    key.replace(['.', '-'], "_").to_uppercase()
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let tokens_path = manifest.join("tokens.json");
    println!("cargo:rerun-if-changed={}", tokens_path.display());
    let raw = fs::read_to_string(&tokens_path).expect("tokens.json");
    let tokens: Value = serde_json::from_str(&raw).expect("tokens json");
    let colors = tokens["color"].as_object().expect("color tokens");

    let mut rust = String::from("pub mod generated {\n    use iced::Color;\n\n");
    rust.push_str("    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {\n        Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)\n    }\n\n");

    let mut qss = String::from("/* Generated from shared/design/tokens.json. Do not edit. */\n");
    let mut qml = String::from("// Generated from shared/design/tokens.json. Do not edit.\npragma Singleton\nimport QtQuick\n\nQtObject {\n");
    let mut css =
        String::from("/* Generated from shared/design/tokens.json. Do not edit. */\n:root {\n");

    for (key, value) in colors {
        let hex = value.as_str().expect("color hex");
        let (r, g, b) = hex_rgb(hex);
        let name = ident(key);
        rust.push_str(&format!(
            "    pub const {name}_HEX: &str = \"{hex}\";\n    pub const {name}: Color = rgb({r}, {g}, {b});\n"
        ));
        let css_name = key.replace('.', "-");
        qss.push_str(&format!("/* {key} */\n"));
        qml.push_str(&format!(
            "    readonly property color {}: \"{}\"\n",
            key.replace('.', "_"),
            hex
        ));
        css.push_str(&format!("  --dankos-{css_name}: {hex};\n"));
    }

    let layout = tokens["layout"].as_object().expect("layout");
    for (key, value) in layout {
        let n = value.as_u64().expect("layout number");
        rust.push_str(&format!(
            "    pub const LAYOUT_{}: f32 = {n}.0;\n",
            ident(key)
        ));
        qml.push_str(&format!(
            "    readonly property int layout_{}: {}\n",
            key, n
        ));
    }

    let radius = tokens["radius"].as_object().expect("radius");
    for (key, value) in radius {
        let n = value.as_u64().expect("radius number");
        rust.push_str(&format!(
            "    pub const RADIUS_{}: f32 = {n}.0;\n",
            ident(key)
        ));
        qml.push_str(&format!(
            "    readonly property int radius_{}: {}\n",
            key, n
        ));
    }

    rust.push_str("}\n");
    qml.push_str("}\n");
    css.push_str("}\n");

    qss.push_str(
        r#"
QWidget {
  background: #070708;
  color: #F2F2F3;
  font-family: "Inter", "Noto Sans";
  font-size: 14px;
}
QMainWindow, QDialog {
  background: #070708;
}
QFrame#sidebar, QWidget#sidebar {
  background: #131314;
}
QPushButton {
  min-height: 44px;
  border-radius: 12px;
  padding: 0 16px;
  background: #202021;
  color: #F2F2F3;
  border: 1px solid #343438;
}
QPushButton#primary {
  background: #3CC8D2;
  color: #070708;
  border: none;
}
QPushButton#primary:hover { background: #62D5DD; }
QPushButton#primary:pressed { background: #2FB2BC; }
QLineEdit {
  min-height: 48px;
  border-radius: 24px;
  background: #202021;
  color: #F2F2F3;
  border: 1px solid #85858E;
  padding: 0 16px;
}
QScrollBar:vertical {
  width: 8px;
  background: #070708;
}
QScrollBar::handle:vertical {
  background: #343438;
  border-radius: 4px;
  min-height: 24px;
}
"#,
    );

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("tokens.rs"), rust).unwrap();

    let generated = manifest.join("generated");
    fs::create_dir_all(&generated).ok();
    fs::write(generated.join("dankos-theme.qss"), qss).ok();
    fs::write(generated.join("DankOSTokens.qml"), qml).ok();
    fs::write(generated.join("dankos-tokens.css"), css).ok();
}
