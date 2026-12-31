use std::fs;
use std::path::PathBuf;

pub fn notes_dir(conversation_id: &str) -> PathBuf {
    crate::paths::builder_data()
        .join("notes")
        .join(conversation_id)
}

pub fn save_note(conversation_id: &str, body: &str) -> Result<PathBuf, String> {
    let dir = notes_dir(conversation_id);
    crate::paths::ensure_private_dir(&dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let path = dir.join(format!("{stamp}.md"));
    fs::write(&path, body).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

pub fn banner_counts(before: u32, after: u32) -> String {
    format!("Compacted {before} → {after} tokens")
}
