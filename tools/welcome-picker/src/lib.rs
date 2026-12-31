pub mod distro;
pub mod executor;
#[cfg(feature = "gui")]
pub mod gui;
pub mod manifest;
pub mod planner;
pub mod toml_lite;

#[cfg(test)]
mod tests {
    use crate::distro::DistroConfig;
    use crate::manifest::{InstallMethod, ToolCatalog, ToolCategory, ToolStatus};
    use crate::planner::InstallPlan;
    use std::path::Path;

    #[test]
    fn validates_repo_distro_toml() {
        let path = Path::new("../../distro.toml");
        let cfg = DistroConfig::from_file(path).expect("distro.toml should parse and validate");
        assert_eq!(cfg.codename, "dank-os");
        assert_eq!(cfg.display_name, "DankOS");
        assert_eq!(cfg.iso_label, "DANKOS_01");
        assert_eq!(cfg.vendor, "Shard Works Studios");
        assert_eq!(cfg.default_browser, "brave");
        assert_eq!(cfg.calamares_bootloader, "limine");
        assert_eq!(cfg.immutable_bootloader, "limine");
        assert_eq!(cfg.immutable_engine, "arkdep");
    }

    #[test]
    fn validates_repo_optional_tools_manifest() {
        let path = Path::new("../../packages/optional-tools.toml");
        let cat =
            ToolCatalog::from_file(path).expect("optional-tools.toml should parse and validate");
        assert!(cat.tools.len() >= 25, "expected full verified tool catalog");
        assert_eq!(cat.tools[0].id, "dankbot");
        assert_eq!(cat.tools[0].name, "DankBot");

        let grouped = cat.grouped();
        assert!(grouped.contains_key(&ToolCategory::GameDev));
        assert!(grouped.contains_key(&ToolCategory::Art3d2d));
        assert!(grouped.contains_key(&ToolCategory::AudioVideoStreaming));
        assert!(grouped.contains_key(&ToolCategory::GamingLaunchers));
        assert!(grouped.contains_key(&ToolCategory::LocalAi));

        let obst = cat.find("obst").expect("OBST slot must exist");
        assert_eq!(obst.status, ToolStatus::Available);
        assert_eq!(obst.method, InstallMethod::Setup);
        assert_eq!(obst.package, "dankos-setup-off-brand-studio");
        let cursor = cat.find("cursor").expect("Cursor slot must exist");
        assert_eq!(cursor.status, ToolStatus::Available);
        assert_eq!(cursor.method, InstallMethod::Setup);
        assert_eq!(cursor.package, "dankos-setup-cursor");
        let codex = cat.find("codex").expect("Codex slot must exist");
        assert_eq!(codex.status, ToolStatus::Available);
        assert_eq!(codex.method, InstallMethod::Setup);
        assert_eq!(codex.package, "dankos-setup-codex");
        let dp = cat
            .find("dankprinter")
            .expect("DankPrinter slot must exist");
        assert_eq!(dp.status, ToolStatus::Available);
        assert_eq!(dp.method, InstallMethod::Setup);
        assert_eq!(dp.package, "dankos-setup-dank-printer");
        let cb = cat.find("chatterbox").expect("Chatterbox slot must exist");
        assert_eq!(cb.status, ToolStatus::Available);
        assert_eq!(cb.method, InstallMethod::Setup);
        assert_eq!(cb.package, "dankos-setup-chatterbox");
        let orv = cat
            .find("openreel-video")
            .expect("OpenReel Video slot must exist");
        assert_eq!(orv.status, ToolStatus::Available);
        assert_eq!(orv.method, InstallMethod::Setup);
        assert_eq!(orv.package, "dankos-setup-openreel-video");

        // Verify Steam is default selected and Local AI tools are strictly opt-in
        assert!(cat.find("steam").unwrap().default_selected);
        for ai_tool in grouped.get(&ToolCategory::LocalAi).unwrap() {
            assert!(!ai_tool.default_selected, "{} must be opt-in", ai_tool.id);
        }

        // Verify Spawn is the official desktop AppImage and Talos Engine is marked waitlist
        let spawn = cat.find("spawn").unwrap();
        assert_eq!(spawn.method, InstallMethod::AppImage);
        assert_eq!(spawn.name, "Spawn Desktop");
        assert_eq!(
            spawn.package,
            "https://spawnfile.io/desktop/releases/Spawn-latest.AppImage"
        );
        assert!(spawn.description.contains("https://www.spawn.co/download"));
        let talos = cat.find("talos-engine").unwrap();
        assert_eq!(talos.status, ToolStatus::Waitlist);
    }

    #[test]
    fn builds_grouped_install_plan_and_handles_planned_slots() {
        let path = Path::new("../../packages/optional-tools.toml");
        let cat = ToolCatalog::from_file(path).unwrap();
        let plan = InstallPlan::build(
            &cat,
            &[
                "steam",
                "godot",
                "trenchbroom",
                "bottles",
                "spawn",
                "dankprinter",
                "talos-engine",
            ],
        )
        .expect("plan should build");

        assert_eq!(plan.pacman, vec!["steam", "godot"]);
        assert_eq!(plan.aur, vec!["trenchbroom-bin"]);
        assert_eq!(plan.flatpak, vec!["com.usebottles.bottles"]);
        assert_eq!(plan.appimages.len(), 1);
        assert_eq!(plan.skipped_notices.len(), 1);

        let cmds = plan.render_commands();
        assert!(cmds
            .iter()
            .any(|c| c.contains("pacman -Sy --needed steam godot")));
        assert!(cmds
            .iter()
            .any(|c| c.contains("curl -fSL -o ~/.local/bin/Spawn.AppImage ")));
    }

    #[test]
    fn manifest_lists_brave_platform_shortcuts_and_optional_hyprland() {
        let path = Path::new("../../packages/optional-tools.toml");
        let cat = ToolCatalog::from_file(path).unwrap();

        for (id, url) in [
            ("rumble", "https://rumble.com"),
            ("kick", "https://kick.com"),
            ("x", "https://x.com"),
        ] {
            let tool = cat.find(id).unwrap_or_else(|| panic!("{id} must exist"));
            assert_eq!(tool.category, ToolCategory::Platforms);
            assert_eq!(tool.method, InstallMethod::WebApp);
            assert_eq!(tool.package, url);
            assert!(!tool.default_selected, "{id} must be opt-in");
        }

        let hypr = cat
            .find("hyprland-session")
            .expect("Hyprland session must exist");
        assert_eq!(hypr.category, ToolCategory::DesktopSessions);
        assert_eq!(hypr.method, InstallMethod::Setup);
        assert_eq!(hypr.package, "dankos-setup-hyprland");
        assert!(!hypr.default_selected, "Hyprland must stay optional");

        let perf = cat
            .find("performance-tweaks")
            .expect("performance toggle must exist");
        assert_eq!(perf.category, ToolCategory::DesktopSessions);
        assert_eq!(perf.method, InstallMethod::Setup);
        assert_eq!(perf.package, "dankos-setup-performance");
        assert!(perf.default_selected, "performance defaults ship enabled");

        let plan = InstallPlan::build(&cat, &["rumble", "kick", "x", "hyprland-session"]).unwrap();
        assert_eq!(plan.webapps.len(), 3);
        assert_eq!(plan.setups.len(), 1);
        assert!(
            plan.pacman.is_empty(),
            "shortcuts and setup add no pacman step"
        );
        let cmds = plan.render_commands();
        assert!(cmds
            .iter()
            .any(|c| c.contains("brave --app=https://kick.com")));
        assert!(cmds
            .iter()
            .any(|c| c.contains("/usr/local/bin/dankos-setup-hyprland")));
        assert!(!cmds
            .join(
                "
"
            )
            .to_ascii_lowercase()
            .contains("firefox"));
    }

    #[test]
    fn rejects_unknown_setup_scripts_and_unsafe_ids() {
        let unknown_setup = r#"
[[tools]]
id = "evil"
name = "Evil"
category = "desktop_sessions"
method = "setup"
package = "rm-everything"
default_selected = false
status = "available"
description = "Not whitelisted"
"#;
        let err = ToolCatalog::parse(unknown_setup).unwrap_err();
        assert!(err.contains("unknown setup script"));

        let bad_url = unknown_setup
            .replace(r#"method = "setup""#, r#"method = "webapp""#)
            .replace("rm-everything", "http://insecure.example");
        let err = ToolCatalog::parse(&bad_url).unwrap_err();
        assert!(err.contains("https:// URL"));

        let unsafe_id = unknown_setup.replace(r#"id = "evil""#, r#"id = "../evil""#);
        let err = ToolCatalog::parse(&unsafe_id).unwrap_err();
        assert!(err.contains("id may only contain"), "{err}");
    }

    #[test]
    fn rejects_duplicate_tool_ids() {
        let bad = r#"
[[tools]]
id = "godot"
name = "Godot"
category = "game_dev"
method = "pacman"
package = "godot"
default_selected = false
status = "available"
description = "Engine"

[[tools]]
id = "godot"
name = "Godot Dup"
category = "game_dev"
method = "pacman"
package = "godot"
default_selected = false
status = "available"
description = "Dup"
"#;
        let err = ToolCatalog::parse(bad).unwrap_err();
        assert!(err.contains("duplicate tool id"));
    }

    #[test]
    fn rejects_firefox_as_default_browser() {
        let bad = r##"
[distro]
codename = "test-os"
display_name = "TestOS"
iso_label = "TEST_01"
tagline = "Test"
vendor = "Shard Works Studios"
version = "0.1.0"
default_browser = "firefox"

[branding]
accent_hex = "#7C5CFF"

[editions]
calamares_bootloader = "limine"
immutable_bootloader = "limine"
immutable_engine = "arkdep"
"##;
        let err = DistroConfig::parse(bad).unwrap_err();
        assert!(err.contains("must not be firefox"));
    }
}
