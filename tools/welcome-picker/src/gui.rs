//! Native Wayland/X11 GUI for the DankOS Welcome & Optional Tool Picker.
//!
//! Built with `iced` 0.13 in a clean Elm-style MVU architecture using the
//! Spawn game app dark obsidian palette (`#070708`, `#131314`, `#FAFAFA`, `#3CC8D2`, `#719DEF`).

use crate::distro::DistroConfig;
use crate::executor::{self, Elevation, ExecutionReport, GpuVendor};
use crate::manifest::{InstallMethod, ToolCatalog, ToolCategory, ToolEntry, ToolStatus};
use crate::planner::InstallPlan;
use iced::theme::Palette;
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, row, scrollable, text, Space,
};
use iced::{Alignment, Border, Color, Element, Length, Task, Theme};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CategoryFilter {
    All,
    Category(ToolCategory),
}

impl CategoryFilter {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Category(ToolCategory::GameDev) => "Game Dev",
            Self::Category(ToolCategory::Art3d2d) => "3D & 2D Art",
            Self::Category(ToolCategory::AudioVideoStreaming) => "Audio, Video & Streaming",
            Self::Category(ToolCategory::GamingLaunchers) => "Gaming Launchers",
            Self::Category(ToolCategory::LocalAi) => "Local AI",
            Self::Category(ToolCategory::Platforms) => "Platforms",
            Self::Category(ToolCategory::DesktopSessions) => "Sessions",
        }
    }

    const ALL_TABS: [Self; 8] = [
        Self::All,
        Self::Category(ToolCategory::LocalAi),
        Self::Category(ToolCategory::GameDev),
        Self::Category(ToolCategory::Art3d2d),
        Self::Category(ToolCategory::AudioVideoStreaming),
        Self::Category(ToolCategory::GamingLaunchers),
        Self::Category(ToolCategory::Platforms),
        Self::Category(ToolCategory::DesktopSessions),
    ];
}

#[derive(Debug, Clone)]
enum Message {
    SelectCategory(CategoryFilter),
    ToggleTool(String, bool),
    SelectRecommended,
    ClearAll,
    ToggleDryRun(bool),
    StartInstall,
    InstallFinished(ExecutionReport),
    DismissAutostart,
    OpenShortcuts,
    ToggleTiling,
}

struct WelcomeApp {
    distro: DistroConfig,
    catalog: ToolCatalog,
    gpu: GpuVendor,
    active_filter: CategoryFilter,
    selected: BTreeSet<String>,
    dry_run: bool,
    installing: bool,
    status_line: String,
    log_lines: Vec<String>,
    autostart_dismissed: bool,
    tiling_on: bool,
}

impl WelcomeApp {
    fn new(distro: DistroConfig, catalog: ToolCatalog) -> (Self, Task<Message>) {
        let gpu = executor::detect_gpu_vendor();
        let selected = catalog
            .tools
            .iter()
            .filter(|t| t.status == ToolStatus::Available && t.default_selected)
            .map(|t| t.id.clone())
            .collect();
        let autostart_dismissed = executor::is_welcome_done(&executor::default_config_dir());

        (
            Self {
                distro,
                catalog,
                gpu,
                active_filter: CategoryFilter::All,
                selected,
                dry_run: true,
                installing: false,
                status_line: "Pick your tools and click Install Selected.".to_string(),
                log_lines: Vec::new(),
                autostart_dismissed,
                tiling_on: tiling_enabled(),
            },
            Task::none(),
        )
    }

    fn title(&self) -> String {
        format!("{} Welcome & Tool Picker", self.distro.display_name)
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "DankOS Spawn".to_string(),
            Palette {
                background: SPAWN_OBSIDIAN,
                text: SPAWN_TEXT,
                primary: SPAWN_CYAN,
                success: color_rgb(0x3D, 0xDC, 0x97),
                danger: color_rgb(0xFF, 0x5C, 0x7C),
            },
        )
    }

    fn current_plan(&self) -> InstallPlan {
        let ids: Vec<&str> = self.selected.iter().map(String::as_str).collect();
        InstallPlan::build(&self.catalog, &ids).unwrap_or_default()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectCategory(filter) => {
                self.active_filter = filter;
                Task::none()
            }
            Message::ToggleTool(id, checked) => {
                if !self.installing {
                    if checked {
                        self.selected.insert(id);
                    } else {
                        self.selected.remove(&id);
                    }
                }
                Task::none()
            }
            Message::SelectRecommended => {
                if !self.installing {
                    self.selected = self
                        .catalog
                        .tools
                        .iter()
                        .filter(|t| t.status == ToolStatus::Available && t.default_selected)
                        .map(|t| t.id.clone())
                        .collect();
                    self.status_line = format!(
                        "Selected {} recommended default tool(s).",
                        self.selected.len()
                    );
                }
                Task::none()
            }
            Message::ClearAll => {
                if !self.installing {
                    self.selected.clear();
                    self.status_line = "Cleared all selections.".to_string();
                }
                Task::none()
            }
            Message::ToggleDryRun(val) => {
                if !self.installing {
                    self.dry_run = val;
                }
                Task::none()
            }
            Message::StartInstall => {
                if self.installing || self.selected.is_empty() {
                    return Task::none();
                }
                let plan = self.current_plan();
                let gpu = self.gpu;
                let dry_run = self.dry_run;
                let apps_dir = executor::default_applications_dir();
                let steps = executor::build_steps(&plan, gpu, Elevation::Pkexec, &apps_dir);

                self.installing = true;
                self.log_lines.clear();
                self.status_line = if dry_run {
                    format!("Running dry-run preview ({} step(s))...", steps.len())
                } else {
                    format!("Installing selected tools ({} step(s))...", steps.len())
                };

                Task::perform(
                    async move {
                        let (tx, rx) = iced::futures::channel::oneshot::channel();
                        std::thread::spawn(move || {
                            let report = executor::execute_steps(&steps, gpu, dry_run);
                            let _ = tx.send(report);
                        });
                        rx.await.unwrap_or(ExecutionReport {
                            dry_run,
                            gpu,
                            steps: Vec::new(),
                            succeeded: false,
                        })
                    },
                    Message::InstallFinished,
                )
            }
            Message::InstallFinished(report) => {
                self.installing = false;
                self.log_lines.clear();
                for step in &report.steps {
                    let prefix = if step.success { "[OK]" } else { "[ERR]" };
                    self.log_lines
                        .push(format!("{prefix} {} -> {}", step.label, step.command));
                    if !step.output.is_empty() {
                        self.log_lines.push(step.output.clone());
                    }
                }
                if report.succeeded {
                    if report.dry_run {
                        self.status_line = format!(
                            "Dry run succeeded ({} step(s) previewed). Uncheck Dry Run to install.",
                            report.steps.len()
                        );
                    } else {
                        self.status_line = format!(
                            "Installation complete ({} step(s) succeeded)!",
                            report.steps.len()
                        );
                    }
                } else {
                    self.status_line =
                        "Installation stopped on an error — see output log below.".to_string();
                }
                Task::none()
            }
            Message::OpenShortcuts => {
                let _ = std::process::Command::new("/usr/local/bin/dankos-keybinds")
                    .arg("overlay")
                    .spawn()
                    .or_else(|_| {
                        std::process::Command::new("dankos-keybinds")
                            .arg("overlay")
                            .spawn()
                    });
                Task::none()
            }
            Message::ToggleTiling => {
                let next = !self.tiling_on;
                let arg = if next { "on" } else { "off" };
                let status = std::process::Command::new("/usr/local/bin/dankos-keybinds")
                    .arg(arg)
                    .status()
                    .or_else(|_| {
                        std::process::Command::new("dankos-keybinds")
                            .arg(arg)
                            .status()
                    });
                match status {
                    Ok(s) if s.success() => {
                        self.tiling_on = next;
                        self.status_line =
                            format!("Tiling layer {}.", if next { "on" } else { "off" });
                    }
                    Ok(_) | Err(_) => {
                        self.status_line =
                            "Could not change the tiling layer. Is dankos-keybinds installed?"
                                .to_string();
                    }
                }
                Task::none()
            }
            Message::DismissAutostart => {
                match executor::mark_welcome_done(&executor::default_config_dir()) {
                    Ok(path) => {
                        self.autostart_dismissed = true;
                        self.status_line =
                            format!("First-boot autostart disabled ({}).", path.display());
                    }
                    Err(err) => {
                        self.status_line = format!("Could not save preference: {err}");
                    }
                }
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let header = container(
            row![
                column![
                    row![
                        text(&self.distro.display_name).size(28).color(SPAWN_TEXT),
                        Space::with_width(10),
                        badge(format!("v{}", self.distro.version), SPAWN_CYAN),
                        Space::with_width(8),
                        badge(format!("GPU: {}", self.gpu.label()), SPAWN_SURFACE_ALT),
                    ]
                    .align_y(Alignment::Center),
                    text(format!(
                        "{}  •  by {}",
                        self.distro.tagline, self.distro.vendor
                    ))
                    .size(14)
                    .color(SPAWN_TEXT_MUTED),
                    text("DankBot is built in. Hold Super for about 400 ms to talk. Tap Super opens the launcher.")
                        .size(14)
                        .color(SPAWN_CYAN),
                ]
                .spacing(4),
                Space::with_width(Length::Fill),
                button(text("Shortcuts"))
                    .on_press(Message::OpenShortcuts)
                    .style(button::secondary),
                button(text(if self.tiling_on {
                    "Tiling On"
                } else {
                    "Tiling Off"
                }))
                .on_press(Message::ToggleTiling)
                .style(if self.tiling_on {
                    button::primary
                } else {
                    button::secondary
                }),
                button(text(if self.autostart_dismissed {
                    "Autostart Off"
                } else {
                    "Don't Show on Login"
                }))
                .on_press_maybe((!self.autostart_dismissed).then_some(Message::DismissAutostart))
                .style(button::secondary),
            ]
            .align_y(Alignment::Center),
        )
        .padding([14, 18])
        .width(Length::Fill)
        .style(surface_box);

        // Category filter tabs
        let mut tabs = row![].spacing(6);
        for filter in CategoryFilter::ALL_TABS {
            let is_active = self.active_filter == filter;
            let tab_btn = button(text(filter.label()).size(13))
                .padding([7, 8])
                .style(if is_active {
                    button::primary
                } else {
                    button::secondary
                })
                .on_press(Message::SelectCategory(filter));
            tabs = tabs.push(tab_btn);
        }

        // Quick action bar
        let quick_bar = row![
            button(text("Select Recommended").size(13))
                .on_press_maybe((!self.installing).then_some(Message::SelectRecommended))
                .style(button::secondary),
            button(text("Clear All").size(13))
                .on_press_maybe((!self.installing).then_some(Message::ClearAll))
                .style(button::secondary),
            Space::with_width(Length::Fill),
            text(format!("{} selected", self.selected.len()))
                .size(13)
                .color(SPAWN_TEXT_MUTED),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        // Filtered tool list
        let mut tool_rows = column![].spacing(8);
        for tool in &self.catalog.tools {
            let matches_filter = match self.active_filter {
                CategoryFilter::All => true,
                CategoryFilter::Category(cat) => tool.category == cat,
            };
            if matches_filter {
                tool_rows = tool_rows.push(self.view_tool_row(tool));
            }
        }

        let tool_list = scrollable(tool_rows).height(Length::Fill);

        // Right-hand live install plan & executor output panel
        let plan = self.current_plan();
        let steps = executor::build_steps(
            &plan,
            self.gpu,
            Elevation::Pkexec,
            &executor::default_applications_dir(),
        );

        let mut plan_preview = column![].spacing(6);
        if steps.is_empty() {
            plan_preview = plan_preview.push(
                text("No tools selected yet.")
                    .size(13)
                    .color(SPAWN_TEXT_MUTED),
            );
        } else {
            for step in &steps {
                plan_preview = plan_preview.push(
                    container(
                        column![
                            text(step.label.clone()).size(12).color(SPAWN_BLUE),
                            text(step.display_command()).size(12).color(SPAWN_TEXT),
                        ]
                        .spacing(2),
                    )
                    .padding(8)
                    .width(Length::Fill)
                    .style(code_box),
                );
            }
        }

        let mut log_col = column![].spacing(4);
        if self.log_lines.is_empty() {
            log_col = log_col.push(
                text("Command output will appear here.")
                    .size(12)
                    .color(SPAWN_TEXT_MUTED),
            );
        } else {
            for line in &self.log_lines {
                log_col = log_col.push(text(line.clone()).size(12).color(SPAWN_TEXT));
            }
        }

        let install_label = if self.installing {
            "Running..."
        } else if self.dry_run {
            "Preview Install (Dry Run)"
        } else {
            "Install Selected"
        };

        let right_panel = container(
            column![
                text("Live Install Plan").size(16).color(SPAWN_TEXT),
                scrollable(plan_preview).height(Length::FillPortion(2)),
                horizontal_rule(1),
                row![
                    checkbox("Dry Run", self.dry_run)
                        .on_toggle_maybe((!self.installing).then_some(Message::ToggleDryRun)),
                    Space::with_width(Length::Fill),
                    button(text(install_label).size(14))
                        .padding([9, 16])
                        .style(button::primary)
                        .on_press_maybe(
                            (!self.installing && !self.selected.is_empty())
                                .then_some(Message::StartInstall)
                        ),
                ]
                .align_y(Alignment::Center),
                text(&self.status_line)
                    .size(12)
                    .color(color_rgb(0x3D, 0xDC, 0x97)),
                horizontal_rule(1),
                text("Execution Output").size(14).color(SPAWN_TEXT),
                container(scrollable(log_col).height(Length::Fill))
                    .padding(8)
                    .width(Length::Fill)
                    .height(Length::FillPortion(2))
                    .style(code_box),
            ]
            .spacing(10),
        )
        .padding(14)
        .width(Length::FillPortion(2))
        .height(Length::Fill)
        .style(surface_box);

        let left_panel = column![tabs, quick_bar, tool_list]
            .spacing(10)
            .width(Length::FillPortion(3))
            .height(Length::Fill);

        let body = row![left_panel, right_panel]
            .spacing(14)
            .height(Length::Fill);

        container(column![header, body].spacing(14))
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_tool_row<'a>(&self, tool: &'a ToolEntry) -> Element<'a, Message> {
        let is_selected = self.selected.contains(&tool.id);
        let method_badge = match tool.method {
            InstallMethod::Pacman => badge("pacman", color_rgb(0x27, 0x4C, 0x77)),
            InstallMethod::Aur => badge("AUR", color_rgb(0x52, 0x3B, 0x7A)),
            InstallMethod::Flatpak => badge("Flatpak", color_rgb(0x24, 0x5B, 0x5B)),
            InstallMethod::AppImage => badge("AppImage", color_rgb(0x8C, 0x4A, 0x1F)),
            InstallMethod::External => badge("External", color_rgb(0x47, 0x4B, 0x59)),
            InstallMethod::Planned => badge("Planned", color_rgb(0x47, 0x4B, 0x59)),
            InstallMethod::WebApp => badge("Brave shortcut", color_rgb(0x1F, 0x5F, 0x66)),
            InstallMethod::Setup => badge("Setup", color_rgb(0x2F, 0x4A, 0x7A)),
        };

        let left_control: Element<'_, Message> = match tool.status {
            ToolStatus::Available => {
                let id = tool.id.clone();
                checkbox(&tool.name, is_selected)
                    .on_toggle_maybe(
                        (!self.installing)
                            .then_some(move |checked| Message::ToggleTool(id.clone(), checked)),
                    )
                    .into()
            }
            ToolStatus::Waitlist => row![
                text(&tool.name).size(15).color(SPAWN_TEXT_MUTED),
                Space::with_width(8),
                badge("Waitlist", color_rgb(0x7A, 0x5C, 0x1E)),
            ]
            .align_y(Alignment::Center)
            .into(),
            ToolStatus::Planned => row![
                text(&tool.name).size(15).color(SPAWN_TEXT_MUTED),
                Space::with_width(8),
                badge("Planned", color_rgb(0x43, 0x4B, 0x5E)),
            ]
            .align_y(Alignment::Center)
            .into(),
        };

        container(
            column![
                row![left_control, Space::with_width(Length::Fill), method_badge]
                    .align_y(Alignment::Center),
                text(&tool.description).size(12).color(SPAWN_TEXT_MUTED),
            ]
            .spacing(5),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .style(surface_box)
        .into()
    }
}

/// Spawn-matched obsidian background (`#070708`).
const SPAWN_OBSIDIAN: Color = Color::from_rgb(7.0 / 255.0, 7.0 / 255.0, 8.0 / 255.0);
/// Spawn game app raised surface (`#131314`).
const SPAWN_SURFACE: Color = Color::from_rgb(19.0 / 255.0, 19.0 / 255.0, 20.0 / 255.0);
/// Spawn game app secondary surface (`#202021`).
const SPAWN_SURFACE_ALT: Color = Color::from_rgb(32.0 / 255.0, 32.0 / 255.0, 33.0 / 255.0);
/// Spawn game app border (`#262626`).
const SPAWN_BORDER: Color = Color::from_rgb(38.0 / 255.0, 38.0 / 255.0, 38.0 / 255.0);
/// Spawn game app crisp white primary text (`#FAFAFA`).
const SPAWN_TEXT: Color = Color::from_rgb(250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0);
/// Spawn game app muted secondary text (`#9CA3AF`).
const SPAWN_TEXT_MUTED: Color = Color::from_rgb(156.0 / 255.0, 163.0 / 255.0, 175.0 / 255.0);
/// Spawn game app primary cyan-teal accent (`#3CC8D2`).
const SPAWN_CYAN: Color = Color::from_rgb(60.0 / 255.0, 200.0 / 255.0, 210.0 / 255.0);
/// Spawn game app electric blue secondary accent (`#719DEF`).
const SPAWN_BLUE: Color = Color::from_rgb(113.0 / 255.0, 157.0 / 255.0, 239.0 / 255.0);

fn color_rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

fn badge<'a>(label: impl Into<String>, bg: Color) -> Element<'a, Message> {
    let fg = if bg == SPAWN_CYAN {
        SPAWN_OBSIDIAN
    } else {
        SPAWN_TEXT
    };
    container(text(label.into()).size(11).color(fg))
        .padding([3, 8])
        .style(move |_theme| container::Style {
            background: Some(bg.into()),
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

fn surface_box(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SPAWN_SURFACE.into()),
        border: Border {
            color: SPAWN_BORDER,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn code_box(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SPAWN_OBSIDIAN.into()),
        border: Border {
            color: SPAWN_BORDER,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

fn tiling_enabled() -> bool {
    std::process::Command::new("/usr/local/bin/dankos-keybinds")
        .arg("status")
        .output()
        .or_else(|_| {
            std::process::Command::new("dankos-keybinds")
                .arg("status")
                .output()
        })
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_some_and(|s| s.lines().any(|l| l == "tiling=on"))
}

/// Launches the native `iced` GUI window.
pub fn run(distro: DistroConfig, catalog: ToolCatalog) -> Result<(), String> {
    let init_distro = Arc::new(distro);
    let init_catalog = Arc::new(catalog);

    iced::application(WelcomeApp::title, WelcomeApp::update, WelcomeApp::view)
        .theme(WelcomeApp::theme)
        .window_size((1100.0, 760.0))
        .run_with(move || WelcomeApp::new((*init_distro).clone(), (*init_catalog).clone()))
        .map_err(|e| format!("GUI exited with error: {e}"))
}
