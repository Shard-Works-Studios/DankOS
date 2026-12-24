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

        let grouped = cat.grouped();
        assert!(grouped.contains_key(&ToolCategory::GameDev));
        assert!(grouped.contains_key(&ToolCategory::Art3d2d));
        assert!(grouped.contains_key(&ToolCategory::AudioVideoStreaming));
        assert!(grouped.contains_key(&ToolCategory::GamingLaunchers));
        assert!(grouped.contains_key(&ToolCategory::LocalAi));

        // Verify reserved custom slots exist cleanly
        let obst = cat.find("obst").expect("OBST slot must exist");
        assert_eq!(obst.status, ToolStatus::Planned);
        let dp = cat
            .find("dankprinter")
            .expect("DankPrinter slot must exist");
        assert_eq!(dp.status, ToolStatus::Planned);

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
        assert_eq!(plan.skipped_notices.len(), 2);

        let cmds = plan.render_commands();
        assert!(cmds
            .iter()
            .any(|c| c.contains("pacman -S --needed steam godot")));
        assert!(cmds
            .iter()
            .any(|c| c.contains("curl -fSL -o ~/.local/bin/Spawn.AppImage ")));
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
