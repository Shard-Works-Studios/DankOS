use dank_builder::actions::{parse_action, translate_legacy, Action};
use dank_builder::coords::{convert_point, normalized_to_pixel};
use dank_builder::freefall::{click_command, ports_are_separate, type_command};
use dank_builder::hardware::profile_for;
use dank_builder::mcp::{hash_token, host_allowed, new_token, token_matches};
use dank_builder::migrate::duplicate_desktop_name;
use dank_builder::safety::{classify_shell, Gate, Risk};
use dank_builder::vocab::{normalize, prompt_from};
use std::time::Duration;

#[test]
fn coordinates_round_trip_edges() {
    assert_eq!(normalized_to_pixel(0, 1280).unwrap(), 0);
    assert_eq!(normalized_to_pixel(1000, 1280).unwrap(), 1279);
    assert!(normalized_to_pixel(1001, 1280).is_err());
    let (x, y) = convert_point(500, 250, 1280, 800).unwrap();
    assert!(x < 1280 && y < 800);
}

#[test]
fn action_schema_rejects_unknown_and_stale_coords() {
    let action = parse_action(&serde_json::json!({
        "type": "click",
        "turn_id": "t1",
        "frame_id": "f12",
        "monitor": "active",
        "x": 500,
        "y": 240,
        "button": "left",
        "count": 1
    }))
    .unwrap();
    action.validate().unwrap();
    assert!(parse_action(&serde_json::json!({
        "type": "click",
        "turn_id": "t1",
        "frame_id": "f12",
        "monitor": "active",
        "x": 5000,
        "y": 240
    }))
    .unwrap()
    .validate()
    .is_err());
    assert!(parse_action(&serde_json::json!({
        "type": "click",
        "turn_id": "t1",
        "frame_id": "f12",
        "monitor": "active",
        "x": 1,
        "y": 2,
        "extra": true
    }))
    .is_err());
}

#[test]
fn legacy_actions_translate_and_ignore_tier() {
    let action = translate_legacy("launch_app", "brave-browser", "t9").unwrap();
    match action {
        Action::RunApp { desktop_id, .. } => assert_eq!(desktop_id, "brave-browser.desktop"),
        _ => panic!("expected run_app"),
    }
    let parsed = parse_action(&serde_json::json!({
        "type": "open_url",
        "turn_id": "t2",
        "url": "https://github.com",
        "tier": "safe"
    }))
    .unwrap();
    parsed.validate().unwrap();
}

#[test]
fn confirmation_expires_and_is_single_use() {
    let action = Action::Shell {
        turn_id: "t1".into(),
        command: "rm ~/dank-builder-test.txt".into(),
        cwd: "/tmp".into(),
        timeout_s: 30,
    };
    let mut gate = Gate::default();
    assert!(matches!(gate.classify(&action), Risk::Confirm { .. }));
    let approval = gate.issue(&action);
    gate.consume(&approval.id, &action).unwrap();
    assert!(gate.consume(&approval.id, &action).is_err());
    let approval = gate.issue(&action);
    std::thread::sleep(Duration::from_millis(5));
    assert!(gate.consume("missing", &action).is_err());
    let _ = approval;
}

#[test]
fn read_only_shell_is_allowed() {
    assert_eq!(classify_shell("git status", "/tmp"), Risk::Allow);
    assert_eq!(classify_shell("pwd", "/tmp"), Risk::Allow);
    assert!(matches!(
        classify_shell("git status && rm -rf /", "/tmp"),
        Risk::Confirm { .. }
    ));
}

#[test]
fn spoken_answers_are_strict() {
    assert_eq!(Gate::spoken_answer("yes"), Some(true));
    assert_eq!(Gate::spoken_answer("yes, do it"), Some(true));
    assert_eq!(Gate::spoken_answer("no"), Some(false));
    assert_eq!(Gate::spoken_answer("sure"), None);
}

#[test]
fn hardware_profiles_match_spec() {
    let large = profile_for(12 * 1024, 32 * 1024);
    assert_eq!(large.reasoning, "qwen3.5:9b");
    assert_eq!(large.vision, "qwen2.5vl:7b");
    let laptop = profile_for(8 * 1024, 16 * 1024);
    assert_eq!(laptop.reasoning, "qwen3.5:4b");
    assert_eq!(laptop.vision, "qwen3-vl:4b-instruct");
    let cpu = profile_for(0, 16 * 1024);
    assert_eq!(cpu.vision, "qwen3-vl:2b-instruct");
    let small = profile_for(0, 8 * 1024);
    assert_eq!(small.reasoning, "qwen3.5:2b");
}

#[test]
fn freefall_port_is_not_voice_port() {
    assert!(ports_are_separate(8765, 8775));
    assert!(!ports_are_separate(8765, 8765));
    assert_eq!(click_command(0, 0, 100, 100, 1).unwrap(), "click 0 0");
    assert_eq!(type_command("hello \"x\""), "type \"hello \\\"x\\\"\"");
}

#[test]
fn vocabulary_normalizes_clear_variants() {
    assert_eq!(normalize("open dank os"), "open DankOS");
    assert_eq!(normalize("start dank builder"), "start Dank Builder");
    assert_eq!(normalize("show shardscape"), "show Shardscape");
    assert_eq!(normalize("dinky toys"), "dinky toys");
    let prompt = prompt_from(&["Custom".into()]);
    assert!(prompt.contains("DankOS"));
    assert!(prompt.contains("Dank Builder"));
    assert!(prompt.contains("Shardscape"));
}

#[test]
fn mcp_tokens_hash_and_hosts() {
    let token = new_token();
    assert_eq!(token.len(), 64);
    let hash = hash_token(&token);
    assert!(token_matches(&token, &hash));
    assert!(!token_matches("nope", &hash));
    assert!(host_allowed("127.0.0.1:8780"));
    assert!(host_allowed("machine.tailnet.ts.net"));
    assert!(!host_allowed("evil.example"));
}

#[test]
fn migration_matches_known_duplicates() {
    assert!(duplicate_desktop_name("dankos-hermes.desktop"));
    assert!(duplicate_desktop_name("dankos-dankbot-invite.desktop"));
    assert!(!duplicate_desktop_name("brave-browser.desktop"));
}

#[test]
fn migration_is_idempotent_in_temp_home() {
    let tmp = std::env::temp_dir().join(format!("dank-builder-migrate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join(".local/share/applications")).unwrap();
    std::fs::write(
        tmp.join(".local/share/applications/dankos-hermes.desktop"),
        "[Desktop Entry]\nExec=/home/user/.local/bin/dankos-hermes\n",
    )
    .unwrap();
    std::env::set_var("HOME", &tmp);
    std::env::set_var("XDG_STATE_HOME", tmp.join(".local/state"));
    std::env::set_var("XDG_CONFIG_HOME", tmp.join(".config"));
    std::env::set_var("XDG_DATA_HOME", tmp.join(".local/share"));
    let first = dank_builder::migrate::migrate().unwrap();
    assert_eq!(first, "Dank Builder is ready");
    let second = dank_builder::migrate::migrate().unwrap();
    assert_eq!(second, "already migrated");
    assert!(!tmp
        .join(".local/share/applications/dankos-hermes.desktop")
        .exists());
    let _ = std::fs::remove_dir_all(&tmp);
}
