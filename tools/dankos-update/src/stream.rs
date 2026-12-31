use crate::config::UpdateConfig;
use crate::sys::{command_exists, rooted, run_capture};
use minisign_verify::{PublicKey, Signature};
use std::fs;
use std::path::Path;

pub fn verify_minisign(message: &[u8], signature: &str, pubkey: &str) -> Result<(), String> {
    let key = PublicKey::from_base64(pubkey.trim()).map_err(|e| e.to_string())?;
    let sig = Signature::decode(signature).map_err(|e| e.to_string())?;
    key.verify(message, &sig, false).map_err(|e| e.to_string())
}

pub fn load_pubkey() -> Result<String, String> {
    let path = rooted("/usr/share/dankos/dankos-update.pub");
    fs::read_to_string(&path).map_err(|_| format!("missing {}", path.display()))
}

pub fn fetch_signed_manifest(cfg: &UpdateConfig) -> Result<String, String> {
    if !cfg.image_stream_ready() {
        return Err("image stream disabled".into());
    }
    let base = cfg.image_stream_url.trim_end_matches('/');
    let manifest_url = format!("{base}/dankos-image.manifest");
    let sig_url = format!("{base}/dankos-image.manifest.minisig");
    let manifest = http_get(&manifest_url)?;
    let signature = http_get(&sig_url)?;
    let pubkey = load_pubkey()?;
    verify_minisign(manifest.as_bytes(), &signature, &pubkey)?;
    Ok(manifest)
}

fn http_get(url: &str) -> Result<String, String> {
    if !command_exists("curl") {
        return Err("curl is required to fetch the image stream".into());
    }
    let (code, stdout, stderr) = run_capture("curl", &["-fsSL", url]);
    if code == 0 {
        Ok(stdout)
    } else {
        Err(if stderr.trim().is_empty() {
            format!("failed to fetch {url}")
        } else {
            stderr
        })
    }
}

pub fn split_limit_ok(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.len() < 2 * 1024 * 1024 * 1024)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_signature() {
        let err = verify_minisign(b"manifest", "not-a-signature", "not-a-key");
        assert!(err.is_err());
    }
}
