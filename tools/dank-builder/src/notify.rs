use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationMap {
    pub conversation_id: String,
    pub message_id: String,
}

pub fn map_path() -> std::path::PathBuf {
    crate::paths::builder_state().join("notifications.json")
}

pub fn remember(id: u32, conversation_id: &str, message_id: &str) -> Result<(), String> {
    crate::paths::ensure_private_dir(&crate::paths::builder_state()).map_err(|e| e.to_string())?;
    let mut map = load()?;
    map.insert(
        id.to_string(),
        NotificationMap {
            conversation_id: conversation_id.into(),
            message_id: message_id.into(),
        },
    );
    fs::write(
        map_path(),
        serde_json::to_vec_pretty(&map).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn load() -> Result<HashMap<String, NotificationMap>, String> {
    let path = map_path();
    if !path.exists() {
        return Ok(HashMap::new());
    }
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn lookup(id: u32) -> Option<NotificationMap> {
    load().ok()?.get(&id.to_string()).cloned()
}

pub fn notification_hints() -> Vec<(&'static str, &'static str)> {
    vec![("desktop-entry", "dank-builder"), ("transient", "false")]
}
