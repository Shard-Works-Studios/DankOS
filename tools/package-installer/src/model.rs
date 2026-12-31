#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PackageSource {
    Arch,
    Aur,
    Flatpak,
    AppImage,
}

impl PackageSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Arch => "Arch",
            Self::Aur => "AUR",
            Self::Flatpak => "Flatpak",
            Self::AppImage => "AppImage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFilter {
    All,
    Source(PackageSource),
}

impl SourceFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Source(source) => source.label(),
        }
    }

    pub fn matches(self, source: PackageSource) -> bool {
        match self {
            Self::All => true,
            Self::Source(expected) => expected == source,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub source: PackageSource,
    pub exec_command: Option<String>,
    pub desktop_id: Option<String>,
    pub removable: bool,
    pub immutable_notice: Option<String>,
    pub icon: Option<String>,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub source: PackageSource,
    pub installed: bool,
    pub votes: Option<u64>,
    pub icon: Option<String>,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionResult {
    pub success: bool,
    pub summary: String,
    pub output: String,
}

impl ActionResult {
    pub fn ok(summary: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            success: true,
            summary: summary.into(),
            output: output.into(),
        }
    }

    pub fn err(summary: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            success: false,
            summary: summary.into(),
            output: output.into(),
        }
    }
}

pub fn curated_description(id: &str) -> Option<&'static str> {
    let key = id.to_ascii_lowercase();
    match key.as_str() {
        "steam" => Some("Valve's gaming platform for Windows and Linux games with Proton support."),
        "heroic-games-launcher-bin" | "com.heroicgameslauncher.hgl" | "heroic" => {
            Some("Open-source Linux launcher for Epic Games, GOG, and Amazon Games.")
        }
        "openbnet" | "openbattlenet" => {
            Some("Open-source Rust Battle.net client by Glorious Eggroll using umu-launcher.")
        }
        "lutris" | "net.lutris.lutris" => {
            Some("Unified open-source game manager for Wine, Proton, emulators, and PC launchers.")
        }
        "com.vysp3r.protonplus" | "protonplus" => {
            Some("Fast native GTK4 manager for installing and updating GE-Proton, Wine, and DXVK.")
        }
        "protontricks" => {
            Some("Run Winetricks commands inside Steam Proton game prefixes for mods and fixes.")
        }
        "goverlay" => {
            Some("Graphical configurator for MangoHud FPS overlays, ReplaySorcery, and vkBasalt.")
        }
        "lact" => {
            Some("Linux GPU control app for AMD, NVIDIA, and Intel fan curves, clocks, and power limits.")
        }
        "prismlauncher" | "org.prismlauncher.prismlauncher" => {
            Some("Open-source Minecraft launcher with modpack management and multiple instances.")
        }
        "openrgb" => {
            Some("Open-source RGB lighting controller for keyboards, mice, motherboards, and fans.")
        }
        "com.usebottles.bottles" | "bottles" => {
            Some("Run Windows software and games in isolated, pre-configured Wine environments.")
        }
        "blender" => {
            Some("Complete 3D modeling, sculpting, animation, rigging, VFX, and rendering suite.")
        }
        "godot" => {
            Some("Lightweight open-source 2D and 3D game engine with GDScript and C# support.")
        }
        "krita" => {
            Some("Professional open-source digital painting, concept art, and 2D animation studio.")
        }
        "obs-studio" | "com.obsproject.studio" => {
            Some("Live streaming and screen recording studio with hardware encoding and scenes.")
        }
        "net.blockbench.blockbench" | "blockbench" => {
            Some("Low-poly 3D model and texture editor built for stylized games and voxels.")
        }
        "brave-bin" | "brave" => {
            Some("Fast, privacy-focused Chromium web browser with built-in ad and tracker blocking.")
        }
        "virt-manager" => {
            Some("Desktop virtual machine manager for QEMU/KVM guests with GPU and display controls.")
        }
        "kdenlive" => {
            Some("Multi-track open-source video editor for gameplay clips, trailers, and streams.")
        }
        "gimp" => {
            Some("Open-source image editor for textures, thumbnails, and photo retouching.")
        }
        "discord" | "com.discordapp.discord" => {
            Some("Voice, video, and text chat app for gaming communities and dev teams.")
        }
        _ => None,
    }
}

pub fn curated_catalog() -> Vec<AvailableApp> {
    vec![
        AvailableApp {
            id: "com.heroicgameslauncher.hgl".to_string(),
            name: "Heroic Games Launcher".to_string(),
            version: "Flathub".to_string(),
            description: "Open-source Linux launcher for Epic Games, GOG, and Amazon Games.".to_string(),
            source: PackageSource::Flatpak,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "com.vysp3r.ProtonPlus".to_string(),
            name: "ProtonPlus".to_string(),
            version: "Flathub".to_string(),
            description: "Fast native GTK4 manager for installing and updating GE-Proton, Wine, and DXVK.".to_string(),
            source: PackageSource::Flatpak,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "com.usebottles.bottles".to_string(),
            name: "Bottles".to_string(),
            version: "Flathub".to_string(),
            description: "Run Windows software and games in isolated, pre-configured Wine environments.".to_string(),
            source: PackageSource::Flatpak,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "net.blockbench.Blockbench".to_string(),
            name: "Blockbench".to_string(),
            version: "Flathub".to_string(),
            description: "Low-poly 3D model and texture editor built for stylized games and voxels.".to_string(),
            source: PackageSource::Flatpak,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "lutris".to_string(),
            name: "Lutris".to_string(),
            version: "extra".to_string(),
            description: "Unified open-source game manager for Wine, Proton, emulators, and PC launchers.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "goverlay".to_string(),
            name: "GOverlay".to_string(),
            version: "extra".to_string(),
            description: "Graphical configurator for MangoHud FPS overlays, ReplaySorcery, and vkBasalt.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "protontricks".to_string(),
            name: "Protontricks".to_string(),
            version: "extra".to_string(),
            description: "Run Winetricks commands inside Steam Proton game prefixes for mods and fixes.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "lact".to_string(),
            name: "LACT".to_string(),
            version: "extra".to_string(),
            description: "Linux GPU control app for AMD, NVIDIA, and Intel fan curves, clocks, and power limits.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "prismlauncher".to_string(),
            name: "Prism Launcher".to_string(),
            version: "extra".to_string(),
            description: "Open-source Minecraft launcher with modpack management and multiple instances.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "openrgb".to_string(),
            name: "OpenRGB".to_string(),
            version: "extra".to_string(),
            description: "Open-source RGB lighting controller for keyboards, mice, motherboards, and fans.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "blender".to_string(),
            name: "Blender".to_string(),
            version: "extra".to_string(),
            description: "Complete 3D modeling, sculpting, animation, rigging, VFX, and rendering suite.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "godot".to_string(),
            name: "Godot Engine".to_string(),
            version: "extra".to_string(),
            description: "Lightweight open-source 2D and 3D game engine with GDScript and C# support.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "obs-studio".to_string(),
            name: "OBS Studio".to_string(),
            version: "extra".to_string(),
            description: "Live streaming and screen recording studio with hardware encoding and scenes.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "virt-manager".to_string(),
            name: "Virtual Machine Manager".to_string(),
            version: "extra".to_string(),
            description: "Desktop virtual machine manager for QEMU/KVM guests with GPU and display controls.".to_string(),
            source: PackageSource::Arch,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
        AvailableApp {
            id: "heroic-games-launcher-bin".to_string(),
            name: "Heroic Games Launcher (AUR)".to_string(),
            version: "AUR".to_string(),
            description: "Native Arch package for Epic Games, GOG, and Amazon Games from the AUR.".to_string(),
            source: PackageSource::Aur,
            installed: false,
            votes: None,
            icon: None,
            category: "Apps".to_string(),
        },
    ]
}
