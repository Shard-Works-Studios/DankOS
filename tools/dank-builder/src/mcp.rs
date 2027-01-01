use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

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
        offbrand_studio_client(),
    ]
}

pub fn offbrand_studio_client() -> McpServer {
    McpServer {
        name: "off-brand-studio".into(),
        command: Some("/usr/bin/dank-builder-mcp".into()),
        args: vec!["off-brand-studio".into()],
        url: None,
        enabled: false,
        lazy: true,
        idle_timeout_seconds: 60,
        builtin: false,
        trust: "trusted".into(),
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffBrandEndpoint {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub token: String,
}

impl OffBrandEndpoint {
    pub fn url(&self) -> String {
        format!("http://{}:{}{}", self.host, self.port, self.path)
    }
}

pub fn default_offbrand_profile_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("OFFBRAND_PROFILE_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    crate::paths::home_dir().join(".config/off-brand-studio")
}

pub fn resolve_offbrand_studio_endpoint(profile_dir: &Path) -> Result<OffBrandEndpoint, String> {
    let broadcaster_dir = profile_dir.join("broadcaster");
    let endpoint_path = broadcaster_dir.join("mcp-endpoint.json");
    let token_path = broadcaster_dir.join("mcp-token");

    let endpoint_raw = fs::read_to_string(&endpoint_path)
        .map_err(|e| format!("failed to read {}: {e}", endpoint_path.display()))?;
    let endpoint_json: serde_json::Value = serde_json::from_str(&endpoint_raw)
        .map_err(|e| format!("invalid {}: {e}", endpoint_path.display()))?;

    let token = fs::read_to_string(&token_path)
        .map_err(|e| format!("failed to read {}: {e}", token_path.display()))?
        .trim()
        .to_string();
    if token.is_empty() {
        return Err(format!("empty token in {}", token_path.display()));
    }

    let (host, port, path) = parse_local_offbrand_target(&endpoint_json)?;
    Ok(OffBrandEndpoint {
        host,
        port,
        path,
        token,
    })
}

fn parse_local_offbrand_target(value: &serde_json::Value) -> Result<(String, u16, String), String> {
    if let Some(raw_url) = value
        .get("url")
        .or_else(|| value.get("endpoint"))
        .or_else(|| value.get("addr"))
        .and_then(|v| v.as_str())
    {
        return parse_local_url(raw_url);
    }
    let host = value
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("127.0.0.1")
        .trim();
    let port = value
        .get("port")
        .and_then(|v| v.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p > 0)
        .ok_or_else(|| "missing valid port in mcp-endpoint.json".to_string())?;
    if !is_loopback_host(host) {
        return Err(format!(
            "refusing non-localhost Off-Brand Studio host: {host}"
        ));
    }
    let path = value.get("path").and_then(|v| v.as_str()).unwrap_or("/mcp");
    let normalized_path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    Ok((host.to_string(), port, normalized_path))
}

fn parse_local_url(raw: &str) -> Result<(String, u16, String), String> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    if trimmed.starts_with("https://") {
        return Err("Off-Brand Studio client connects on localhost HTTP only (no tunnel)".into());
    }
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, format!("/{p}")),
        None => (rest, "/mcp".to_string()),
    };
    let (host, port_str) = authority
        .rsplit_once(':')
        .ok_or_else(|| format!("missing port in Off-Brand Studio endpoint: {raw}"))?;
    if !is_loopback_host(host) {
        return Err(format!(
            "refusing non-localhost Off-Brand Studio host: {host}"
        ));
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| format!("invalid port in Off-Brand Studio endpoint: {raw}"))?;
    if port == 0 {
        return Err("port must be non-zero".into());
    }
    Ok((host.to_string(), port, path))
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1")
}
