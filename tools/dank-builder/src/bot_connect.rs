pub fn local_bot_link(port: u16, token: &str) -> String {
    format!("http://127.0.0.1:{port}/mcp?token={token}")
}

pub fn cloud_bot_link(cloud_base: &str, token: &str) -> String {
    let host = cloud_host(cloud_base);
    format!("https://{host}/mcp?token={token}")
}

pub fn cloud_endpoint_url(cloud_base: &str) -> String {
    let host = cloud_host(cloud_base);
    format!("https://{host}/mcp")
}

pub fn local_bot_invite(port: u16, token: &str) -> String {
    format!(
        "Hey bot! Plug into my Dank Builder right here so you can help on this computer:\n{}\n(Connect this MCP URL. Risky actions still need my approval in the app.)",
        local_bot_link(port, token)
    )
}

pub fn cloud_bot_invite(cloud_base: &str, token: &str) -> String {
    format!(
        "Hey bot! Plug into my Dank Builder over HTTPS right here so you can help on this computer:\n{}\n(Connect this MCP URL. Risky actions still need my approval in the app.)",
        cloud_bot_link(cloud_base, token)
    )
}

pub fn mcp_json_for_url(url: &str, token: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "dank-builder": {
                "url": url,
                "headers": {
                    "Authorization": format!("Bearer {token}")
                }
            }
        }
    }))
    .unwrap_or_else(|_| "{}".into())
}

pub fn local_mcp_json(port: u16, token: &str) -> String {
    mcp_json_for_url(&format!("http://127.0.0.1:{port}/mcp"), token)
}

pub fn cloud_mcp_json(cloud_base: &str, token: &str) -> String {
    mcp_json_for_url(&cloud_bot_link(cloud_base, token), token)
}

pub fn bridge_status(listening: bool, client: Option<&str>) -> String {
    if !listening {
        return "Bot Bridge Stopped".into();
    }
    match client.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("{name} Connected"),
        None => "Bot Bridge Ready".into(),
    }
}

fn cloud_host(cloud_base: &str) -> String {
    let trimmed = cloud_base.trim().trim_end_matches('/');
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .to_string()
}
