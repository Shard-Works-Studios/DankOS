use dank_builder::mcp::{default_servers, resolve_offbrand_studio_endpoint};
use dank_builder::tokens;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dank-builder-{label}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn offbrand_studio_entry_is_present_and_disabled_by_default() {
    let servers = default_servers();
    let ob = servers
        .iter()
        .find(|s| s.name == "off-brand-studio")
        .expect("off-brand-studio entry missing from default_servers");
    assert!(!ob.enabled);
    assert!(ob.lazy);
    assert!(ob.url.is_none());
    assert_eq!(ob.args, vec!["off-brand-studio"]);
}

#[test]
fn resolves_dynamic_localhost_endpoint_and_token_at_connect_time() {
    let profile = temp_dir("ob-ok");
    let bdir = profile.join("broadcaster");
    fs::create_dir_all(&bdir).unwrap();
    fs::write(
        bdir.join("mcp-endpoint.json"),
        r#"{"url":"http://127.0.0.1:34913/mcp"}"#,
    )
    .unwrap();
    fs::write(
        bdir.join("mcp-token"),
        "runtime-only-local-token
",
    )
    .unwrap();

    let ep = resolve_offbrand_studio_endpoint(&profile).expect("resolve endpoint");
    assert_eq!(ep.host, "127.0.0.1");
    assert_eq!(ep.port, 34913);
    assert_eq!(ep.path, "/mcp");
    assert_eq!(ep.token, "runtime-only-local-token");
    assert_eq!(ep.url(), "http://127.0.0.1:34913/mcp");
    let _ = fs::remove_dir_all(profile);
}

#[test]
fn rejects_tunnel_or_remote_offbrand_endpoint() {
    let profile = temp_dir("ob-bad");
    let bdir = profile.join("broadcaster");
    fs::create_dir_all(&bdir).unwrap();
    fs::write(
        bdir.join("mcp-endpoint.json"),
        r#"{"url":"https://random-tunnel.trycloudflare.com/mcp"}"#,
    )
    .unwrap();
    fs::write(
        bdir.join("mcp-token"),
        "runtime-only-local-token
",
    )
    .unwrap();

    assert!(resolve_offbrand_studio_endpoint(&profile).is_err());
    let _ = fs::remove_dir_all(profile);
}

#[test]
fn tokens_color_reads_nested_design_tokens() {
    assert_eq!(tokens::color("bg.base"), "#070708");
    assert_eq!(tokens::color("accent"), "#3CC8D2");
}
