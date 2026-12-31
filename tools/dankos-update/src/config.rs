use crate::sys::{read_to_string, rooted};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateConfig {
    pub dankos_repo_enabled: bool,
    pub dankos_repo_url: String,
    pub image_stream_enabled: bool,
    pub image_stream_url: String,
    pub keep_deployments: usize,
    pub deployments_dir: PathBuf,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            dankos_repo_enabled: true,
            dankos_repo_url:
                "https://github.com/Shard-Works-Studios/DankOS/releases/latest/download".to_string(),
            image_stream_enabled: true,
            image_stream_url:
                "https://github.com/Shard-Works-Studios/DankOS/releases/latest/download".to_string(),
            keep_deployments: 3,
            deployments_dir: PathBuf::from("/arkdep/deployments"),
        }
    }
}

impl UpdateConfig {
    pub fn load() -> Self {
        let mut cfg = Self::default();
        if let Some(text) = read_to_string(&rooted("/etc/dankos/update.conf")) {
            cfg.apply_text(&text);
        }
        if let Some(text) = read_to_string(&rooted("/etc/dankos/immutable.conf")) {
            cfg.apply_immutable_text(&text);
        }
        cfg
    }

    pub fn apply_text(&mut self, text: &str) {
        for (key, value) in parse_kv(text) {
            match key.as_str() {
                "dankos_repo_enabled" | "DANKOS_REPO_ENABLED" => {
                    self.dankos_repo_enabled = parse_bool(&value);
                }
                "dankos_repo_url" | "DANKOS_REPO_URL" => self.dankos_repo_url = value,
                "image_stream_enabled" | "IMAGE_STREAM_ENABLED" => {
                    self.image_stream_enabled = parse_bool(&value);
                }
                "image_stream_url" | "IMAGE_STREAM_URL" | "DANKOS_IMMUTABLE_REPO_URL" => {
                    if key != "DANKOS_IMMUTABLE_REPO_URL" || self.image_stream_url.is_empty() {
                        self.image_stream_url = value;
                    }
                }
                "keep_deployments" | "ARKDEP_KEEP_DEPLOYMENTS" => {
                    if let Ok(n) = value.parse::<usize>() {
                        if n > 0 {
                            self.keep_deployments = n;
                        }
                    }
                }
                "deployments_dir" | "ARKDEP_DEPLOYMENTS_DIR" if !value.is_empty() => {
                    self.deployments_dir = PathBuf::from(value);
                }
                _ => {}
            }
        }
    }

    fn apply_immutable_text(&mut self, text: &str) {
        for (key, value) in parse_kv(text) {
            match key.as_str() {
                "ARKDEP_KEEP_DEPLOYMENTS" => {
                    if let Ok(n) = value.parse::<usize>() {
                        if n > 0 {
                            self.keep_deployments = n;
                        }
                    }
                }
                "ARKDEP_DEPLOYMENTS_DIR" if !value.is_empty() => {
                    self.deployments_dir = PathBuf::from(value);
                }
                "DANKOS_IMMUTABLE_REPO_URL" if self.image_stream_url.is_empty() => {
                    self.image_stream_url = value;
                }
                _ => {}
            }
        }
    }

    pub fn dankos_repo_ready(&self) -> bool {
        self.dankos_repo_enabled && !self.dankos_repo_url.trim().is_empty()
    }

    pub fn image_stream_ready(&self) -> bool {
        self.image_stream_enabled && !self.image_stream_url.trim().is_empty()
    }
}

pub fn parse_kv(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        out.push((key.trim().to_string(), unquote(value.trim())));
    }
    out
}

fn unquote(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_enable_signed_sources() {
        let cfg = UpdateConfig::default();
        assert!(cfg.dankos_repo_enabled);
        assert!(cfg.image_stream_enabled);
        assert!(cfg.dankos_repo_ready());
        assert!(cfg.image_stream_ready());
        assert_eq!(cfg.keep_deployments, 3);
    }

    #[test]
    fn enabling_repo_requires_url() {
        let mut cfg = UpdateConfig::default();
        cfg.apply_text("dankos_repo_enabled=true\ndankos_repo_url=\n");
        assert!(cfg.dankos_repo_enabled);
        assert!(!cfg.dankos_repo_ready());
        cfg.apply_text(
            "dankos_repo_enabled=true\ndankos_repo_url=https://example.invalid/dankos\n",
        );
        assert!(cfg.dankos_repo_ready());
    }

    #[test]
    fn image_stream_url_alone_does_not_enable_stream() {
        let mut cfg = UpdateConfig::default();
        cfg.apply_text(
            "DANKOS_IMMUTABLE_REPO_URL=\"https://github.com/Shard-Works-Studios/DankOS/releases/latest/download\"\n",
        );
        assert!(cfg.image_stream_enabled);
        assert!(cfg.image_stream_ready());
        assert!(!cfg.image_stream_url.is_empty());
    }

    #[test]
    fn parse_kv_strips_quotes_and_comments() {
        let parsed = parse_kv("# comment\nkeep_deployments=\"4\"\nimage_stream_enabled=false\n");
        assert_eq!(
            parsed,
            vec![
                ("keep_deployments".into(), "4".into()),
                ("image_stream_enabled".into(), "false".into())
            ]
        );
    }
}
