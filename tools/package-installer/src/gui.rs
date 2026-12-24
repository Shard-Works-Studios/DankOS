use crate::appimage;
use crate::backends;
use crate::edition::Edition;
use crate::model::{ActionResult, AvailableApp, InstalledApp, PackageSource, SourceFilter};
use iced::theme::Palette;
use iced::widget::{
    button, column, container, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Border, Color, Element, Length, Size, Task, Theme};
use std::path::PathBuf;

const fn color_rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const SPAWN_OBSIDIAN: Color = color_rgb(0x07, 0x07, 0x08);
const SPAWN_PANEL: Color = color_rgb(0x13, 0x13, 0x14);
const SPAWN_SURFACE: Color = color_rgb(0x20, 0x20, 0x21);
const SPAWN_BORDER: Color = color_rgb(0x2D, 0x2F, 0x34);
const SPAWN_TEXT: Color = color_rgb(0xFA, 0xFA, 0xFA);
const SPAWN_MUTED: Color = color_rgb(0xA0, 0xA4, 0xAB);
const SPAWN_CYAN: Color = color_rgb(0x3C, 0xC8, 0xD2);
const SPAWN_BLUE: Color = color_rgb(0x71, 0x9D, 0xEF);
const SPAWN_SUCCESS: Color = color_rgb(0x3D, 0xDC, 0x97);
const SPAWN_DANGER: Color = color_rgb(0xE0, 0x52, 0x52);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Installed,
    Install,
}

#[derive(Debug, Clone)]
enum Message {
    SwitchTab(ActiveTab),
    RefreshInstalled,
    InstalledLoaded(Vec<InstalledApp>),
    InstalledFilterChanged(String),
    InstalledSourceSelected(SourceFilter),
    OpenApp(InstalledApp),
    RemoveApp(InstalledApp),
    SearchQueryChanged(String),
    InstallSourceSelected(SourceFilter),
    RunSearch,
    SearchCompleted(Vec<AvailableApp>, Option<String>),
    InstallApp(AvailableApp),
    AppImagePathChanged(String),
    InstallLocalAppImage,
    ActionFinished(ActionResult, bool),
}

struct PackageInstallerApp {
    edition: Edition,
    active_tab: ActiveTab,
    installed: Vec<InstalledApp>,
    installed_filter: String,
    installed_source: SourceFilter,
    available: Vec<AvailableApp>,
    search_query: String,
    install_source: SourceFilter,
    appimage_path: String,
    busy: bool,
    status_message: String,
    status_error: bool,
}

impl PackageInstallerApp {
    fn new(edition: Edition, initial_appimage: Option<String>) -> (Self, Task<Message>) {
        let starting_tab = if initial_appimage.is_some() {
            ActiveTab::Install
        } else {
            ActiveTab::Installed
        };
        let appimage_input = initial_appimage.unwrap_or_default();
        let initial_available = backends::search_available("", SourceFilter::All, edition, &[]).0;

        let app = Self {
            edition,
            active_tab: starting_tab,
            installed: Vec::new(),
            installed_filter: String::new(),
            installed_source: SourceFilter::All,
            available: initial_available,
            search_query: String::new(),
            install_source: SourceFilter::All,
            appimage_path: appimage_input,
            busy: true,
            status_message: "Loading installed applications...".to_string(),
            status_error: false,
        };

        let load_task = Task::perform(
            async move { backends::load_installed(edition) },
            Message::InstalledLoaded,
        );

        (app, load_task)
    }

    fn title(&self) -> String {
        format!("DankOS Package Installer — {}", self.edition.label())
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "DankOS Spawn".to_string(),
            Palette {
                background: SPAWN_OBSIDIAN,
                text: SPAWN_TEXT,
                primary: SPAWN_CYAN,
                success: SPAWN_SUCCESS,
                warning: SPAWN_BLUE,
                danger: SPAWN_DANGER,
            },
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchTab(tab) => {
                self.active_tab = tab;
                Task::none()
            }
            Message::RefreshInstalled => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.status_error = false;
                self.status_message = "Refreshing installed applications...".to_string();
                let edition = self.edition;
                Task::perform(
                    async move { backends::load_installed(edition) },
                    Message::InstalledLoaded,
                )
            }
            Message::InstalledLoaded(apps) => {
                self.busy = false;
                let count = apps.len();
                self.installed = apps;
                let (curated, _) = backends::search_available(
                    &self.search_query,
                    self.install_source,
                    self.edition,
                    &self.installed,
                );
                if self.search_query.trim().is_empty() {
                    self.available = curated;
                }
                self.status_error = false;
                self.status_message = format!("Loaded {count} installed application(s).");
                Task::none()
            }
            Message::InstalledFilterChanged(value) => {
                self.installed_filter = value;
                Task::none()
            }
            Message::InstalledSourceSelected(filter) => {
                self.installed_source = filter;
                Task::none()
            }
            Message::OpenApp(app) => {
                let result = backends::open_app(&app);
                self.status_error = !result.success;
                self.status_message = if result.output.is_empty() {
                    result.summary
                } else {
                    format!("{} — {}", result.summary, result.output)
                };
                Task::none()
            }
            Message::RemoveApp(app) => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.status_error = false;
                self.status_message = format!("Removing {}...", app.name);
                let edition = self.edition;
                Task::perform(
                    async move { backends::remove_app(&app, edition) },
                    |res| Message::ActionFinished(res, true),
                )
            }
            Message::SearchQueryChanged(value) => {
                self.search_query = value;
                Task::none()
            }
            Message::InstallSourceSelected(filter) => {
                self.install_source = filter;
                self.trigger_search()
            }
            Message::RunSearch => self.trigger_search(),
            Message::SearchCompleted(results, warning) => {
                self.busy = false;
                let count = results.len();
                self.available = results;
                if let Some(warn) = warning {
                    self.status_error = false;
                    self.status_message = format!("Found {count} result(s). {warn}");
                } else {
                    self.status_error = false;
                    self.status_message = format!("Found {count} matching app(s).");
                }
                Task::none()
            }
            Message::InstallApp(app) => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.status_error = false;
                self.status_message = format!("Installing {} ({})...", app.name, app.source.label());
                let edition = self.edition;
                Task::perform(
                    async move { backends::install_app(&app, edition) },
                    |res| Message::ActionFinished(res, true),
                )
            }
            Message::AppImagePathChanged(value) => {
                self.appimage_path = value;
                Task::none()
            }
            Message::InstallLocalAppImage => {
                if self.busy {
                    return Task::none();
                }
                let path = self.appimage_path.trim().to_string();
                if path.is_empty() {
                    self.status_error = true;
                    self.status_message = "Enter a path to a local .AppImage file first.".to_string();
                    return Task::none();
                }
                self.busy = true;
                self.status_error = false;
                self.status_message = format!("Integrating AppImage {path}...");
                Task::perform(
                    async move { appimage::install_appimage(&PathBuf::from(path)) },
                    |res| Message::ActionFinished(res, true),
                )
            }
            Message::ActionFinished(result, should_refresh) => {
                self.busy = false;
                self.status_error = !result.success;
                self.status_message = if result.output.is_empty() {
                    result.summary
                } else {
                    format!("{} — {}", result.summary, result.output)
                };
                if should_refresh && result.success {
                    let edition = self.edition;
                    return Task::perform(
                        async move { backends::load_installed(edition) },
                        Message::InstalledLoaded,
                    );
                }
                Task::none()
            }
        }
    }

    fn trigger_search(&mut self) -> Task<Message> {
        if self.busy {
            return Task::none();
        }
        self.busy = true;
        self.status_error = false;
        self.status_message = if self.search_query.trim().is_empty() {
            "Loading curated DankOS catalog...".to_string()
        } else {
            format!("Searching for '{}'...", self.search_query.trim())
        };
        let query = self.search_query.clone();
        let filter = self.install_source;
        let edition = self.edition;
        let installed = self.installed.clone();
        Task::perform(
            async move { backends::search_available(&query, filter, edition, &installed) },
            |(results, warning)| Message::SearchCompleted(results, warning),
        )
    }

    fn view(&self) -> Element<'_, Message> {
        let header = self.view_header();
        let body = match self.active_tab {
            ActiveTab::Installed => self.view_installed_tab(),
            ActiveTab::Install => self.view_install_tab(),
        };
        let footer = self.view_footer();

        container(
            column![header, rule::horizontal(1), body, rule::horizontal(1), footer]
                .spacing(12)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_theme| container::Style {
            background: Some(SPAWN_OBSIDIAN.into()),
            text_color: Some(SPAWN_TEXT),
            ..Default::default()
        })
        .into()
    }

    fn view_header(&self) -> Element<'_, Message> {
        let title_col = column![
            text("DankOS Package Installer").size(24).color(SPAWN_TEXT),
            text(format!(
                "{}  •  Arch • AUR • Flatpak • AppImage",
                self.edition.label()
            ))
            .size(13)
            .color(SPAWN_MUTED),
        ]
        .spacing(2);

        let installed_tab = tab_button(
            format!("Installed ({})", self.installed.len()),
            self.active_tab == ActiveTab::Installed,
            Message::SwitchTab(ActiveTab::Installed),
        );
        let install_tab = tab_button(
            "Install".to_string(),
            self.active_tab == ActiveTab::Install,
            Message::SwitchTab(ActiveTab::Install),
        );

        row![
            title_col,
            space::horizontal(),
            row![installed_tab, install_tab].spacing(8),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    fn view_installed_tab(&self) -> Element<'_, Message> {
        let search_box = text_input("Filter installed apps...", &self.installed_filter)
            .on_input(Message::InstalledFilterChanged)
            .padding(10)
            .width(Length::FillPortion(3));

        let refresh_btn = action_button("Refresh", SPAWN_SURFACE, SPAWN_TEXT, Message::RefreshInstalled);

        let filter_pills = row![
            source_pill(SourceFilter::All, self.installed_source == SourceFilter::All, Message::InstalledSourceSelected(SourceFilter::All)),
            source_pill(SourceFilter::Source(PackageSource::Arch), self.installed_source == SourceFilter::Source(PackageSource::Arch), Message::InstalledSourceSelected(SourceFilter::Source(PackageSource::Arch))),
            source_pill(SourceFilter::Source(PackageSource::Aur), self.installed_source == SourceFilter::Source(PackageSource::Aur), Message::InstalledSourceSelected(SourceFilter::Source(PackageSource::Aur))),
            source_pill(SourceFilter::Source(PackageSource::Flatpak), self.installed_source == SourceFilter::Source(PackageSource::Flatpak), Message::InstalledSourceSelected(SourceFilter::Source(PackageSource::Flatpak))),
            source_pill(SourceFilter::Source(PackageSource::AppImage), self.installed_source == SourceFilter::Source(PackageSource::AppImage), Message::InstalledSourceSelected(SourceFilter::Source(PackageSource::AppImage))),
        ]
        .spacing(6);

        let controls = column![
            row![search_box, refresh_btn].spacing(8).align_y(Alignment::Center),
            filter_pills,
        ]
        .spacing(8);

        let needle = self.installed_filter.trim().to_ascii_lowercase();
        let filtered: Vec<&InstalledApp> = self
            .installed
            .iter()
            .filter(|app| {
                self.installed_source.matches(app.source)
                    && (needle.is_empty()
                        || app.name.to_ascii_lowercase().contains(&needle)
                        || app.id.to_ascii_lowercase().contains(&needle)
                        || app.description.to_ascii_lowercase().contains(&needle))
            })
            .collect();

        let mut list = column![].spacing(8).width(Length::Fill);
        if filtered.is_empty() {
            list = list.push(
                container(
                    text("No matching installed apps found. Switch to the Install tab to add new software.")
                        .size(14)
                        .color(SPAWN_MUTED),
                )
                .padding(20)
                .width(Length::Fill)
                .style(panel_style),
            );
        } else {
            for app in filtered {
                list = list.push(self.view_installed_row(app));
            }
        }

        column![
            controls,
            scrollable(list).height(Length::Fill),
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    }

    fn view_installed_row<'a>(&self, app: &'a InstalledApp) -> Element<'a, Message> {
        let header_line = row![
            text(&app.name).size(16).color(SPAWN_TEXT),
            source_badge(app.source),
            text(&app.version).size(12).color(SPAWN_MUTED),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let info_col = column![
            header_line,
            text(&app.description).size(13).color(SPAWN_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill);

        let open_btn = action_button("Open", SPAWN_CYAN, SPAWN_OBSIDIAN, Message::OpenApp(app.clone()));

        let right_action: Element<'a, Message> = if app.removable {
            action_button("Remove", SPAWN_DANGER, SPAWN_TEXT, Message::RemoveApp(app.clone()))
        } else {
            container(
                text(
                    app.immutable_notice
                        .as_deref()
                        .unwrap_or("Included in DankOS image"),
                )
                .size(12)
                .color(SPAWN_MUTED),
            )
            .padding([6, 10])
            .style(surface_badge_style)
            .into()
        };

        container(
            row![info_col, row![open_btn, right_action].spacing(8).align_y(Alignment::Center)]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(14)
        .width(Length::Fill)
        .style(panel_style)
        .into()
    }

    fn view_install_tab(&self) -> Element<'_, Message> {
        let search_input = text_input(
            "Search apps across Arch, AUR, and Flathub...",
            &self.search_query,
        )
        .on_input(Message::SearchQueryChanged)
        .on_submit(Message::RunSearch)
        .padding(10)
        .width(Length::Fill);

        let search_btn = action_button("Search", SPAWN_CYAN, SPAWN_OBSIDIAN, Message::RunSearch);

        let mut pills = row![source_pill(
            SourceFilter::All,
            self.install_source == SourceFilter::All,
            Message::InstallSourceSelected(SourceFilter::All),
        )]
        .spacing(6);

        for &source in self.edition.allowed_sources() {
            let f = SourceFilter::Source(source);
            pills = pills.push(source_pill(
                f,
                self.install_source == f,
                Message::InstallSourceSelected(f),
            ));
        }

        let appimage_input = text_input(
            "Local .AppImage file path (e.g. ~/Downloads/Spawn-latest.AppImage)",
            &self.appimage_path,
        )
        .on_input(Message::AppImagePathChanged)
        .on_submit(Message::InstallLocalAppImage)
        .padding(8)
        .width(Length::Fill);

        let appimage_btn = action_button(
            "Install AppImage",
            SPAWN_BLUE,
            SPAWN_OBSIDIAN,
            Message::InstallLocalAppImage,
        );

        let appimage_bar = container(
            row![appimage_input, appimage_btn]
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .padding(10)
        .width(Length::Fill)
        .style(surface_style);

        let mut header_col = column![
            row![search_input, search_btn].spacing(8).align_y(Alignment::Center),
            pills,
            appimage_bar,
        ]
        .spacing(8);

        if self.edition == Edition::Immutable {
            header_col = header_col.push(
                text("Immutable edition active: Flatpak and AppImage installs are enabled while system Arch packages stay atomic.")
                    .size(12)
                    .color(SPAWN_BLUE),
            );
        }

        let mut list = column![].spacing(8).width(Length::Fill);
        if self.available.is_empty() {
            list = list.push(
                container(
                    text("No matching packages found. Try another keyword or switch source filters.")
                        .size(14)
                        .color(SPAWN_MUTED),
                )
                .padding(20)
                .width(Length::Fill)
                .style(panel_style),
            );
        } else {
            for app in &self.available {
                list = list.push(self.view_available_row(app));
            }
        }

        column![header_col, scrollable(list).height(Length::Fill)]
            .spacing(12)
            .height(Length::Fill)
            .into()
    }

    fn view_available_row<'a>(&self, app: &'a AvailableApp) -> Element<'a, Message> {
        let mut header_line = row![
            text(&app.name).size(16).color(SPAWN_TEXT),
            source_badge(app.source),
            text(&app.version).size(12).color(SPAWN_MUTED),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if let Some(votes) = app.votes {
            header_line = header_line.push(
                text(format!("{votes} votes")).size(12).color(SPAWN_MUTED),
            );
        }

        let info_col = column![
            header_line,
            text(&app.description).size(13).color(SPAWN_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill);

        let right_action: Element<'a, Message> = if app.installed {
            container(text("Installed").size(12).color(SPAWN_SUCCESS))
                .padding([6, 12])
                .style(surface_badge_style)
                .into()
        } else {
            action_button(
                "Install",
                SPAWN_CYAN,
                SPAWN_OBSIDIAN,
                Message::InstallApp(app.clone()),
            )
        };

        container(
            row![info_col, right_action]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(14)
        .width(Length::Fill)
        .style(panel_style)
        .into()
    }

    fn view_footer(&self) -> Element<'_, Message> {
        let status_color = if self.status_error {
            SPAWN_DANGER
        } else if self.busy {
            SPAWN_CYAN
        } else {
            SPAWN_MUTED
        };
        let prefix = if self.busy { "[Working] " } else { "" };
        row![
            text(format!("{prefix}{}", self.status_message))
                .size(13)
                .color(status_color),
            space::horizontal(),
            text("v0.1.0").size(12).color(SPAWN_MUTED),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    }
}

fn tab_button<'a>(label: String, active: bool, msg: Message) -> Element<'a, Message> {
    let bg = if active { SPAWN_CYAN } else { SPAWN_SURFACE };
    let fg = if active { SPAWN_OBSIDIAN } else { SPAWN_TEXT };
    button(text(label).size(14).color(fg))
        .padding([8, 16])
        .on_press(msg)
        .style(move |_theme, _status| button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: if active { SPAWN_CYAN } else { SPAWN_BORDER },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn source_pill<'a>(filter: SourceFilter, active: bool, msg: Message) -> Element<'a, Message> {
    let bg = if active { SPAWN_BLUE } else { SPAWN_SURFACE };
    let fg = if active { SPAWN_OBSIDIAN } else { SPAWN_TEXT };
    button(text(filter.label()).size(12).color(fg))
        .padding([6, 12])
        .on_press(msg)
        .style(move |_theme, _status| button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: if active { SPAWN_BLUE } else { SPAWN_BORDER },
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn action_button<'a>(label: &'a str, bg: Color, fg: Color, msg: Message) -> Element<'a, Message> {
    button(text(label).size(13).color(fg))
        .padding([7, 14])
        .on_press(msg)
        .style(move |_theme, _status| button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: bg,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn source_badge<'a>(source: PackageSource) -> Element<'a, Message> {
    let accent = match source {
        PackageSource::Arch => SPAWN_CYAN,
        PackageSource::Aur => SPAWN_BLUE,
        PackageSource::Flatpak => SPAWN_SUCCESS,
        PackageSource::AppImage => SPAWN_TEXT,
    };
    container(text(source.label()).size(11).color(accent))
        .padding([2, 8])
        .style(move |_theme| container::Style {
            background: Some(SPAWN_SURFACE.into()),
            border: Border {
                color: accent,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SPAWN_PANEL.into()),
        border: Border {
            color: SPAWN_BORDER,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn surface_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SPAWN_SURFACE.into()),
        border: Border {
            color: SPAWN_BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

fn surface_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SPAWN_SURFACE.into()),
        border: Border {
            color: SPAWN_BORDER,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn run(edition: Edition, initial_appimage: Option<String>) -> iced::Result {
    iced::application(
        move || PackageInstallerApp::new(edition, initial_appimage.clone()),
        PackageInstallerApp::update,
        PackageInstallerApp::view,
    )
    .title(PackageInstallerApp::title)
    .theme(PackageInstallerApp::theme)
    .window_size(Size::new(1080.0, 740.0))
    .run()
}
