use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Action {
    #[serde(rename = "screenshot")]
    Screenshot {
        turn_id: String,
        #[serde(default = "active_monitor")]
        monitor: String,
    },
    #[serde(rename = "click")]
    Click {
        turn_id: String,
        frame_id: String,
        monitor: String,
        x: i32,
        y: i32,
        #[serde(default = "left_button")]
        button: String,
        #[serde(default = "one")]
        count: u8,
    },
    #[serde(rename = "type")]
    Type {
        turn_id: String,
        frame_id: String,
        monitor: String,
        text: String,
    },
    #[serde(rename = "key")]
    Key { turn_id: String, keys: Vec<String> },
    #[serde(rename = "scroll")]
    Scroll {
        turn_id: String,
        frame_id: String,
        monitor: String,
        x: i32,
        y: i32,
        dx: i32,
        dy: i32,
    },
    #[serde(rename = "move")]
    Move {
        turn_id: String,
        frame_id: String,
        monitor: String,
        x: i32,
        y: i32,
    },
    #[serde(rename = "drag")]
    Drag {
        turn_id: String,
        frame_id: String,
        monitor: String,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    },
    #[serde(rename = "focus_window")]
    FocusWindow { turn_id: String, desktop_id: String },
    #[serde(rename = "run_app")]
    RunApp { turn_id: String, desktop_id: String },
    #[serde(rename = "open_url")]
    OpenUrl { turn_id: String, url: String },
    #[serde(rename = "shell")]
    Shell {
        turn_id: String,
        command: String,
        cwd: String,
        #[serde(default = "default_timeout")]
        timeout_s: u64,
    },
    #[serde(rename = "volume")]
    Volume { turn_id: String, change: i32 },
    #[serde(rename = "look_at_screen")]
    LookAtScreen { turn_id: String, question: String },
    #[serde(rename = "do_screen_task")]
    DoScreenTask { turn_id: String, goal: String },
}

fn active_monitor() -> String {
    "active".into()
}
fn left_button() -> String {
    "left".into()
}
fn one() -> u8 {
    1
}
fn default_timeout() -> u64 {
    120
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActionResult {
    pub ok: bool,
    #[serde(default)]
    pub exit_code: i32,
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
    #[serde(default)]
    pub frame_id: String,
    #[serde(default)]
    pub summary: String,
}

impl Action {
    pub fn turn_id(&self) -> &str {
        match self {
            Self::Screenshot { turn_id, .. }
            | Self::Click { turn_id, .. }
            | Self::Type { turn_id, .. }
            | Self::Key { turn_id, .. }
            | Self::Scroll { turn_id, .. }
            | Self::Move { turn_id, .. }
            | Self::Drag { turn_id, .. }
            | Self::FocusWindow { turn_id, .. }
            | Self::RunApp { turn_id, .. }
            | Self::OpenUrl { turn_id, .. }
            | Self::Shell { turn_id, .. }
            | Self::Volume { turn_id, .. }
            | Self::LookAtScreen { turn_id, .. }
            | Self::DoScreenTask { turn_id, .. } => turn_id,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.turn_id().trim().is_empty() {
            return Err("turn_id is required".into());
        }
        match self {
            Self::Click {
                x,
                y,
                button,
                count,
                ..
            } => {
                check_norm(*x, *y)?;
                if !matches!(button.as_str(), "left" | "right" | "middle") {
                    return Err("button must be left, right, or middle".into());
                }
                if *count == 0 || *count > 3 {
                    return Err("count must be 1-3".into());
                }
            }
            Self::Type { text, .. } => {
                if text.len() > 4000 {
                    return Err("typed text is too long".into());
                }
            }
            Self::Scroll { x, y, .. } | Self::Move { x, y, .. } => check_norm(*x, *y)?,
            Self::Drag { x1, y1, x2, y2, .. } => {
                check_norm(*x1, *y1)?;
                check_norm(*x2, *y2)?;
            }
            Self::OpenUrl { url, .. } => {
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    return Err("only http and https URLs can be opened".into());
                }
            }
            Self::Shell {
                command, timeout_s, ..
            } => {
                if command.trim().is_empty() {
                    return Err("command is empty".into());
                }
                if *timeout_s == 0 || *timeout_s > 600 {
                    return Err("timeout_s must be 1-600".into());
                }
            }
            Self::Volume { change, .. } if change.abs() > 100 => {
                return Err("volume change must be within 100".into());
            }
            _ => {}
        }
        Ok(())
    }
}

fn check_norm(x: i32, y: i32) -> Result<(), String> {
    if !(0..=1000).contains(&x) || !(0..=1000).contains(&y) {
        return Err("coordinates must be integers 0-1000".into());
    }
    Ok(())
}

pub fn translate_legacy(kind: &str, target: &str, turn_id: &str) -> Result<Action, String> {
    match kind {
        "launch_app" | "run_app" => Ok(Action::RunApp {
            turn_id: turn_id.into(),
            desktop_id: desktop_id(target),
        }),
        "open_url" => Ok(Action::OpenUrl {
            turn_id: turn_id.into(),
            url: target.into(),
        }),
        "run_command" | "shell" => Ok(Action::Shell {
            turn_id: turn_id.into(),
            command: target.into(),
            cwd: crate::paths::home_dir().display().to_string(),
            timeout_s: 120,
        }),
        "focus_window" => Ok(Action::FocusWindow {
            turn_id: turn_id.into(),
            desktop_id: desktop_id(target),
        }),
        other => Err(format!("unsupported legacy action {other}")),
    }
}

fn desktop_id(target: &str) -> String {
    if target.ends_with(".desktop") {
        target.into()
    } else {
        format!("{target}.desktop")
    }
}

pub fn parse_action(value: &serde_json::Value) -> Result<Action, String> {
    if value.get("tier").is_some() {
        let mut cloned = value.clone();
        if let Some(obj) = cloned.as_object_mut() {
            obj.remove("tier");
        }
        serde_json::from_value(cloned).map_err(|e| e.to_string())
    } else {
        serde_json::from_value(value.clone()).map_err(|e| e.to_string())
    }
}
