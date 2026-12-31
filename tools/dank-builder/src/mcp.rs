use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServer {
    pub name: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub enabled: bool,
    pub lazy: bool,
    pub idle_timeout_seconds: u64,
    pub builtin: bool,
    pub trust: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenRecord {
    pub name: String,
    pub hash: String,
    pub grants: Vec<String>,
}

pub fn default_servers() -> Vec<McpServer> {
    vec![
        builtin("filesystem", true),
        builtin("terminal", true),
        builtin("desktop", true),
        builtin("git", false),
        builtin("fetch", false),
    ]
}

fn builtin(name: &str, enabled: bool) -> McpServer {
    McpServer {
        name: name.into(),
        command: Some("/usr/bin/dank-builder-mcp".into()),
        args: vec![name.into()],
        url: None,
        enabled,
        lazy: true,
        idle_timeout_seconds: 60,
        builtin: true,
        trust: "trusted".into(),
    }
}

pub fn hermes_yaml(servers: &[McpServer]) -> String {
    let mut out = String::from("mcp_servers:\n");
    for server in servers {
        out.push_str(&format!("  {}:\n", server.name));
        if let Some(command) = &server.command {
            out.push_str(&format!("    command: {command}\n"));
            out.push_str("    args: [");
            out.push_str(
                &server
                    .args
                    .iter()
                    .map(|a| a.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            out.push_str("]\n");
        }
        if let Some(url) = &server.url {
            out.push_str(&format!("    url: {url}\n"));
        }
        out.push_str(&format!("    enabled: {}\n", server.enabled));
        out.push_str(&format!("    lazy: {}\n", server.lazy));
        out.push_str(&format!(
            "    idle_timeout_seconds: {}\n",
            server.idle_timeout_seconds
        ));
        if !server.builtin {
            out.push_str(&format!("    trust: {}\n", server.trust));
        }
    }
    out
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn new_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn token_matches(token: &str, hash: &str) -> bool {
    hash_token(token) == hash
}

pub fn tokens_path() -> PathBuf {
    crate::paths::builder_state().join("mcp-token-hashes.json")
}

pub fn save_token_hash(name: &str, token: &str, grants: Vec<String>) -> Result<(), String> {
    crate::paths::ensure_private_dir(&crate::paths::builder_state()).map_err(|e| e.to_string())?;
    let mut records = load_token_hashes()?;
    records.retain(|r| r.name != name);
    records.push(TokenRecord {
        name: name.into(),
        hash: hash_token(token),
        grants,
    });
    let path = tokens_path();
    fs::write(
        &path,
        serde_json::to_vec_pretty(&records).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn load_token_hashes() -> Result<Vec<TokenRecord>, String> {
    let path = tokens_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn authorize(header: Option<&str>) -> Result<TokenRecord, String> {
    authorize_request(header, None)
}

pub fn authorize_request(
    header: Option<&str>,
    query_token: Option<&str>,
) -> Result<TokenRecord, String> {
    let presented = bearer_token(header).or_else(|| {
        query_token
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    });
    let Some(token) = presented else {
        return Err("missing token".into());
    };
    for record in load_token_hashes()? {
        if token_matches(&token, &record.hash) {
            return Ok(record);
        }
    }
    if let Ok(stored) = load_or_create_mcp_token() {
        if token_eq(&token, &stored) {
            return Ok(TokenRecord {
                name: "Connect Bot".into(),
                hash: hash_token(&stored),
                grants: vec!["mcp".into()],
            });
        }
    }
    Err("token is invalid or revoked".into())
}

fn bearer_token(header: Option<&str>) -> Option<String> {
    let header = header?;
    header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn token_eq(left: &str, right: &str) -> bool {
    let left = Sha256::digest(left.as_bytes());
    let right = Sha256::digest(right.as_bytes());
    let mut diff = 0u8;
    for i in 0..left.len() {
        diff |= left[i] ^ right[i];
    }
    diff == 0
}

pub fn query_token(query: &str) -> Option<String> {
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key.eq_ignore_ascii_case("token") {
            let token = percent_decode(value);
            if !token.is_empty() {
                return Some(token);
            }
        }
    }
    None
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).trim().to_string()
}

pub fn mcp_token_path() -> PathBuf {
    crate::paths::builder_state().join("mcp-token")
}

pub fn load_or_create_mcp_token() -> Result<String, String> {
    let path = mcp_token_path();
    if let Ok(text) = fs::read_to_string(&path) {
        let token = text.trim().to_string();
        if token.len() >= 32 {
            return Ok(token);
        }
    }
    rotate_mcp_token()
}

pub fn rotate_mcp_token() -> Result<String, String> {
    crate::paths::ensure_private_dir(&crate::paths::builder_state()).map_err(|e| e.to_string())?;
    let token = new_token();
    let path = mcp_token_path();
    let tmp = path.with_extension("token.tmp");
    fs::write(&tmp, token.as_bytes()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    save_token_hash("Connect Bot", &token, vec!["mcp".into()])?;
    Ok(token)
}

pub fn origin_allowed(origin: Option<&str>, host: Option<&str>) -> bool {
    let Some(origin) = origin.map(str::trim).filter(|value| !value.is_empty()) else {
        return true;
    };
    if origin.eq_ignore_ascii_case("null") {
        return true;
    }
    let Some(origin_host) = origin_host(origin) else {
        return false;
    };
    if matches!(origin_host.as_str(), "127.0.0.1" | "localhost" | "::1") {
        return true;
    }
    let Some(host) = host.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    let host_name = host.split(':').next().unwrap_or(host);
    if matches!(host_name, "127.0.0.1" | "localhost" | "::1") {
        return false;
    }
    origin_host.eq_ignore_ascii_case(host_name)
        || host_name.ends_with(".ts.net")
        || host_name.ends_with(".trycloudflare.com")
}

fn origin_host(origin: &str) -> Option<String> {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))?;
    let host = rest.split('/').next()?.split(':').next()?;
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

pub fn schema_cache_entry(server: &McpServer, tools: &[serde_json::Value]) -> serde_json::Value {
    let fingerprint = fingerprint(server);
    serde_json::json!({
        "fingerprint": fingerprint,
        "tools": tools,
        "utility_tools": [],
        "written_at": chrono::Local::now().timestamp()
    })
}

pub fn fingerprint(server: &McpServer) -> String {
    let payload = serde_json::json!({
        "command": server.command,
        "args": server.args,
        "url": server.url,
        "transport": serde_json::Value::Null,
        "tools_include": [],
        "tools_exclude": [],
    });
    let raw = serde_json::to_string(&payload).unwrap_or_default();
    hex::encode(Sha256::digest(raw.as_bytes()))[..16].to_string()
}

pub fn seed_schema_cache(servers: &[McpServer]) -> Result<PathBuf, String> {
    let dir = crate::paths::hermes_home().join("cache");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("mcp_schema_cache.json");
    let mut map: BTreeMap<String, serde_json::Value> = if path.exists() {
        serde_json::from_slice(&fs::read(&path).unwrap_or_default()).unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    for server in servers {
        map.insert(
            server.name.clone(),
            schema_cache_entry(server, &builtin_tools(&server.name)),
        );
    }
    fs::write(
        &path,
        serde_json::to_vec_pretty(&map).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(path)
}

fn builtin_tools(name: &str) -> Vec<serde_json::Value> {
    match name {
        "filesystem" => vec![tool("read_file", "Read a file under the home directory")],
        "terminal" => vec![tool("shell", "Run a command through Dank Builder")],
        "desktop" => vec![
            tool("dankbuilder_screenshot", "Capture the current screen"),
            tool("dankbuilder_look_at_screen", "Describe the current screen"),
            tool("dankbuilder_click", "Click a point on the latest frame"),
            tool("dankbuilder_type", "Type text"),
            tool("dankbuilder_key", "Press keys"),
            tool("dankbuilder_scroll", "Scroll the screen"),
            tool("dankbuilder_run_app", "Open an installed app"),
            tool("dankbuilder_stop", "Stop screen control"),
        ],
        "git" => vec![tool(
            "git_status",
            "Show git status for the selected repository",
        )],
        "fetch" => vec![tool("fetch", "Fetch a public https URL")],
        _ => Vec::new(),
    }
}

fn tool(name: &str, description: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": {}},
        "annotations": {"readOnlyHint": false}
    })
}

pub fn allowed_remote_path(path: &str) -> bool {
    matches!(
        path,
        "/mcp"
            | "/health"
            | "/.well-known/oauth-authorization-server"
            | "/oauth/authorize"
            | "/oauth/token"
    )
}

pub fn host_allowed(host: &str) -> bool {
    let host = host.split(':').next().unwrap_or(host);
    host == "127.0.0.1"
        || host == "localhost"
        || host == "::1"
        || host.ends_with(".ts.net")
        || host.ends_with(".trycloudflare.com")
}
