use crate::appimage;
use crate::backends;
use crate::edition::Edition;
use crate::model::{ActionResult, AvailableApp, InstalledApp, PackageSource, SourceFilter};
use crate::updater;
use dankos_design::chrome::{self, ChromeMessage};
use dankos_design::fonts::{ui_bold, ui_font, ui_semibold};
use dankos_design::icons::{self, lucide};
use dankos_design::widgets::{
    card_shell, empty_state, error_card, grid_columns, hero, installed_badge, nav_row,
    primary_button, search_bar, secondary_button, section_heading, sidebar_width, source_badge,
};
use dankos_design::*;
use iced::widget::{column, container, image, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length, Size, Task};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Discover,
    Browse,
    Installed,
    Updates,
    DankRepo,
    Arch,
    Aur,
    Flatpak,
    AppImage,
    Settings,
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Discover => "Discover",
            Self::Browse => "Browse",
            Self::Installed => "Installed",
            Self::Updates => "Updates",
            Self::DankRepo => "DankOS repo",
            Self::Arch => "Arch",
            Self::Aur => "AUR",
            Self::Flatpak => "Flatpak",
            Self::AppImage => "AppImage",
            Self::Settings => "Settings",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "discover" => Self::Discover,
            "browse" => Self::Browse,
            "installed" => Self::Installed,
            "updates" => Self::Updates,
            "dankos" | "dankos-repo" => Self::DankRepo,
            "arch" => Self::Arch,
            "aur" => Self::Aur,
            "flatpak" => Self::Flatpak,
            "appimage" => Self::AppImage,
            "settings" => Self::Settings,
            _ => return None,
        })
    }

    fn icon(self) -> &'static [u8] {
        match self {
            Self::Discover => icons::COMPASS,
            Self::Browse => icons::GRID,
            Self::Installed => icons::PACKAGE,
            Self::Updates => icons::REFRESH,
            Self::DankRepo => icons::ARCHIVE,
            Self::Arch => icons::BOXES,
            Self::Aur => icons::LAYERS,
            Self::Flatpak => icons::APP_WINDOW,
            Self::AppImage => icons::IMAGE,
            Self::Settings => icons::SETTINGS,
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    Chrome(ChromeMessage),
    Navigate(Page),
    SearchChanged(String),
    ClearSearch,
    RunSearch,
    SearchDone(Vec<AvailableApp>, Option<String>),
    InstalledLoaded(Vec<InstalledApp>),
    Install(AvailableApp),
    Remove(InstalledApp),
    Open(InstalledApp),
    ActionDone(ActionResult),
    ShowAll(String),
    CheckUpdates,
    UpdatesChecked(updater::UpdateStatus),
    ApplyUpdates,
    OpenUpdater,
    AppImagePath(String),
    InstallAppImage,
    WindowResized(Size),
}

struct App {
    edition: Edition,
    page: Page,
    query: String,
    installed: Vec<InstalledApp>,
    available: Vec<AvailableApp>,
    dankos_repo: Vec<AvailableApp>,
    busy: bool,
    error: Option<String>,
    status: String,
    updates: updater::UpdateStatus,
    appimage_path: String,
    maximized: bool,
    width: f32,
    show_all: Option<String>,
}

impl App {
    fn new(edition: Edition, page: Page, appimage: Option<String>) -> (Self, Task<Message>) {
        let app = Self {
            edition,
            page,
            query: String::new(),
            installed: Vec::new(),
            available: backends::search_available("", SourceFilter::All, edition, &[]).0,
            dankos_repo: Vec::new(),
            busy: true,
            error: None,
            status: "Loading installed applications".to_string(),
            updates: updater::UpdateStatus {
                summary: "Checking for updates".to_string(),
                pending: false,
                backend: updater::detect_backend(),
            },
            appimage_path: appimage.unwrap_or_default(),
            maximized: false,
            width: 1440.0,
            show_all: None,
        };
        let load = Task::perform(
            async move { backends::load_installed(edition) },
            Message::InstalledLoaded,
        );
        let boot = if page == Page::Updates {
            Task::perform(async { updater::check_updates() }, Message::UpdatesChecked)
        } else {
            Task::none()
        };
        (app, Task::batch([load, boot]))
    }

    fn title(&self) -> String {
        "DankOS Package Installer".to_string()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Chrome(chrome) => chrome::handle_chrome(chrome, &mut self.maximized),
            Message::Navigate(page) => {
                self.page = page;
                self.show_all = None;
                if page == Page::Updates {
                    return self.update(Message::CheckUpdates);
                }
                if page == Page::DankRepo {
                    self.dankos_repo = backends::list_dankos_repo(&self.installed);
                }
                if matches!(page, Page::Arch | Page::Aur | Page::Flatpak | Page::Browse) {
                    return self.update(Message::RunSearch);
                }
                Task::none()
            }
            Message::SearchChanged(value) => {
                self.query = value;
                Task::none()
            }
            Message::ClearSearch => {
                self.query.clear();
                self.update(Message::RunSearch)
            }
            Message::RunSearch => {
                self.busy = true;
                let query = self.query.clone();
                let filter = match self.page {
                    Page::Arch => SourceFilter::Source(PackageSource::Arch),
                    Page::Aur => SourceFilter::Source(PackageSource::Aur),
                    Page::Flatpak => SourceFilter::Source(PackageSource::Flatpak),
                    Page::AppImage => SourceFilter::Source(PackageSource::AppImage),
                    _ => SourceFilter::All,
                };
                let edition = self.edition;
                let installed = self.installed.clone();
                Task::perform(
                    async move { backends::search_available(&query, filter, edition, &installed) },
                    |(apps, warn)| Message::SearchDone(apps, warn),
                )
            }
            Message::SearchDone(apps, warn) => {
                self.busy = false;
                self.available = apps;
                if let Some(warn) = warn {
                    self.status = warn;
                }
                Task::none()
            }
            Message::InstalledLoaded(apps) => {
                self.busy = false;
                self.installed = apps;
                self.available = backends::search_available(
                    &self.query,
                    SourceFilter::All,
                    self.edition,
                    &self.installed,
                )
                .0;
                self.dankos_repo = backends::list_dankos_repo(&self.installed);
                self.status = format!("{} installed apps", self.installed.len());
                Task::none()
            }
            Message::Install(app) => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.error = None;
                let edition = self.edition;
                Task::perform(
                    async move { backends::install_app(&app, edition) },
                    Message::ActionDone,
                )
            }
            Message::Remove(app) => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                let edition = self.edition;
                Task::perform(
                    async move { backends::remove_app(&app, edition) },
                    Message::ActionDone,
                )
            }
            Message::Open(app) => {
                let result = backends::open_app(&app);
                self.status = result.summary;
                Task::none()
            }
            Message::ActionDone(result) => {
                self.busy = false;
                if result.success {
                    self.status = result.summary;
                    self.error = None;
                    let edition = self.edition;
                    Task::perform(
                        async move { backends::load_installed(edition) },
                        Message::InstalledLoaded,
                    )
                } else {
                    self.error = Some(format!("{}: {}", result.summary, result.output));
                    Task::none()
                }
            }
            Message::ShowAll(section) => {
                self.show_all = Some(section);
                self.page = Page::Browse;
                Task::none()
            }
            Message::CheckUpdates => {
                self.busy = true;
                Task::perform(async { updater::check_updates() }, Message::UpdatesChecked)
            }
            Message::UpdatesChecked(status) => {
                self.busy = false;
                self.updates = status;
                Task::none()
            }
            Message::ApplyUpdates => {
                self.busy = true;
                Task::perform(async { updater::apply_updates() }, Message::ActionDone)
            }
            Message::OpenUpdater => {
                let result = updater::open_updater_window();
                self.status = result.summary;
                Task::none()
            }
            Message::AppImagePath(value) => {
                self.appimage_path = value;
                Task::none()
            }
            Message::InstallAppImage => {
                let path = self.appimage_path.trim().to_string();
                if path.is_empty() {
                    self.error = Some("Choose a local AppImage file first.".to_string());
                    return Task::none();
                }
                self.busy = true;
                Task::perform(
                    async move { appimage::install_appimage(&PathBuf::from(path)) },
                    Message::ActionDone,
                )
            }
            Message::WindowResized(size) => {
                self.width = size.width;
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let collapsed = self.width < 1100.0;
        let sidebar_w = sidebar_width(self.width);
        let pages = [
            Page::Discover,
            Page::Browse,
            Page::Installed,
            Page::Updates,
            Page::DankRepo,
            Page::Arch,
            Page::Aur,
            Page::Flatpak,
            Page::AppImage,
        ];
        let mut nav = column![].spacing(4).padding(12);
        for page in pages {
            nav = nav.push(nav_row(
                page.icon(),
                page.label(),
                self.page == page,
                collapsed,
                Message::Navigate(page),
            ));
        }
        let sidebar = container(
            column![
                nav,
                Space::new().height(Length::Fill),
                nav_row(
                    icons::SETTINGS,
                    "Settings",
                    self.page == Page::Settings,
                    collapsed,
                    Message::Navigate(Page::Settings),
                ),
                text(format!("Version {}", env!("CARGO_PKG_VERSION")))
                    .size(12)
                    .color(TEXT_MUTED),
            ]
            .padding(12)
            .height(Length::Fill),
        )
        .width(Length::Fixed(sidebar_w))
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(BG_SIDEBAR.into()),
            ..Default::default()
        });

        let search = search_bar(
            &self.query,
            "Search apps",
            Message::SearchChanged,
            Message::ClearSearch,
            Message::RunSearch,
        );

        let body = match self.page {
            Page::Discover => self.view_discover(),
            Page::Installed => self.view_installed(),
            Page::Updates => self.view_updates(),
            Page::Settings => self.view_settings(),
            Page::AppImage => self.view_appimage(),
            Page::DankRepo => self.view_grid("DankOS repo", self.dankos_repo.clone()),
            _ => self.view_grid(self.page.label(), self.filtered_available()),
        };

        let main = if let Some(err) = &self.error {
            column![
                search_bar(
                    &self.query,
                    "Search apps",
                    Message::SearchChanged,
                    Message::ClearSearch,
                    Message::RunSearch,
                ),
                error_card(
                    "install",
                    "package installer",
                    "The last action failed",
                    err,
                    Message::RunSearch
                ),
                match self.page {
                    Page::Discover => self.view_discover(),
                    Page::Installed => self.view_installed(),
                    Page::Updates => self.view_updates(),
                    Page::Settings => self.view_settings(),
                    Page::AppImage => self.view_appimage(),
                    Page::DankRepo => self.view_grid("DankOS repo", self.dankos_repo.clone()),
                    _ => self.view_grid(self.page.label(), self.filtered_available()),
                }
            ]
            .spacing(16)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
        } else {
            column![
                search,
                match self.page {
                    Page::Discover => self.view_discover(),
                    Page::Installed => self.view_installed(),
                    Page::Updates => self.view_updates(),
                    Page::Settings => self.view_settings(),
                    Page::AppImage => self.view_appimage(),
                    Page::DankRepo => self.view_grid("DankOS repo", self.dankos_repo.clone()),
                    _ => self.view_grid(self.page.label(), self.filtered_available()),
                }
            ]
            .spacing(24)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
        };
        let _ = body;

        let content = row![
            sidebar,
            container(main).width(Length::Fill).height(Length::Fill)
        ]
        .height(Length::Fill);
        let framed = chrome::window_frame(
            column![
                chrome::title_bar(
                    lucide(icons::PACKAGE, 32.0, ACCENT),
                    "Package Installer",
                    self.page.label(),
                    self.maximized,
                    Message::Chrome,
                ),
                content
            ]
            .into(),
            self.maximized,
        );
        chrome::resize_wrap(framed, self.maximized, Message::Chrome)
    }

    fn filtered_available(&self) -> Vec<AvailableApp> {
        let needle = self.query.trim().to_ascii_lowercase();
        self.available
            .iter()
            .filter(|app| {
                needle.is_empty()
                    || app.name.to_ascii_lowercase().contains(&needle)
                    || app.id.to_ascii_lowercase().contains(&needle)
                    || app.description.to_ascii_lowercase().contains(&needle)
            })
            .cloned()
            .collect()
    }

    fn view_discover(&self) -> Element<'_, Message> {
        let logo = container(lucide(icons::PACKAGE, 72.0, ACCENT))
            .width(Length::Fixed(88.0))
            .height(Length::Fixed(88.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);
        let mut col = column![hero(
            "Find your next app",
            "Install from the DankOS repo, Arch, AUR, Flatpak, and AppImage.",
            "Browse apps",
            Message::Navigate(Page::Browse),
            logo.into(),
        )]
        .spacing(32);

        let apps = self.filtered_available();
        if apps.is_empty() {
            col = col.push(empty_state(
                icons::SEARCH,
                "No apps match your search",
                "Clear the search or pick another source.",
                Some(("Clear search", Message::ClearSearch)),
            ));
            return scrollable(col).height(Length::Fill).into();
        }

        let mut categories: Vec<String> = apps.iter().map(|a| a.category.clone()).collect();
        categories.sort();
        categories.dedup();
        if categories.is_empty() {
            categories.push("Apps".to_string());
        }
        for category in categories {
            let section: Vec<AvailableApp> = apps
                .iter()
                .filter(|a| a.category == category)
                .cloned()
                .collect();
            let shown: Vec<AvailableApp> = if self.show_all.as_deref() == Some(category.as_str()) {
                section.clone()
            } else {
                section.iter().take(6).cloned().collect()
            };
            col = col.push(section_heading(
                match category.as_str() {
                    "Gaming" => "Gaming",
                    "Creative" => "Creative",
                    "Development" => "Development",
                    "Internet" => "Internet",
                    "Audio and video" => "Audio and video",
                    "Office" => "Office",
                    "System" => "System",
                    "DankOS" => "DankOS",
                    _ => "Apps",
                },
                section.len(),
                Message::ShowAll(category.clone()),
            ));
            col = col.push(self.card_grid_available(shown));
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn view_grid(&self, title: &'static str, apps: Vec<AvailableApp>) -> Element<'_, Message> {
        if apps.is_empty() {
            return empty_state(
                icons::SEARCH,
                "No apps match your search",
                "Clear the search or pick another source.",
                Some(("Clear search", Message::ClearSearch)),
            );
        }
        scrollable(
            column![
                text(title).size(26).font(ui_bold()).color(TEXT_PRIMARY),
                self.card_grid_available(apps)
            ]
            .spacing(16),
        )
        .height(Length::Fill)
        .into()
    }

    fn card_grid_available(&self, apps: Vec<AvailableApp>) -> Element<'_, Message> {
        let cols = grid_columns(self.width);
        let mut grid = column![].spacing(16);
        for chunk in apps.chunks(cols) {
            let mut line = row![].spacing(16);
            for app in chunk {
                line = line.push(self.available_card(app.clone()));
            }
            grid = grid.push(line);
        }
        grid.into()
    }

    fn available_card(&self, app: AvailableApp) -> Element<'_, Message> {
        let icon = app_icon(app.icon.clone());
        let action: Element<'_, Message> = if app.installed {
            installed_badge()
        } else {
            primary_button("Install", Some(Message::Install(app.clone())))
        };
        card_shell(
            column![
                row![
                    icon,
                    column![
                        text(app.name.clone())
                            .size(16)
                            .font(ui_semibold())
                            .color(TEXT_PRIMARY),
                        text(truncate(&app.description, 90))
                            .size(12)
                            .font(ui_font())
                            .color(TEXT_MUTED),
                    ]
                    .spacing(4)
                    .width(Length::Fill)
                ]
                .spacing(12),
                row![
                    source_badge(app.source.label()),
                    Space::new().width(Length::Fill),
                    action
                ]
                .align_y(Alignment::Center)
            ]
            .spacing(12)
            .into(),
        )
    }

    fn view_installed(&self) -> Element<'_, Message> {
        let needle = self.query.trim().to_ascii_lowercase();
        let apps: Vec<&InstalledApp> = self
            .installed
            .iter()
            .filter(|app| {
                needle.is_empty()
                    || app.name.to_ascii_lowercase().contains(&needle)
                    || app.id.to_ascii_lowercase().contains(&needle)
            })
            .collect();
        if apps.is_empty() {
            return empty_state(
                icons::PACKAGE,
                "No installed apps match",
                "Clear the search or install something from Discover.",
                Some(("Clear search", Message::ClearSearch)),
            );
        }
        let cols = grid_columns(self.width);
        let mut grid = column![text("Installed")
            .size(26)
            .font(ui_bold())
            .color(TEXT_PRIMARY)]
        .spacing(16);
        for chunk in apps.chunks(cols) {
            let mut line = row![].spacing(16);
            for app in chunk {
                line = line.push(self.installed_card((*app).clone()));
            }
            grid = grid.push(line);
        }
        scrollable(grid).height(Length::Fill).into()
    }

    fn installed_card(&self, app: InstalledApp) -> Element<'_, Message> {
        let mut actions =
            row![secondary_button("Open", Some(Message::Open(app.clone())))].spacing(8);
        if app.removable {
            actions = actions.push(secondary_button(
                "Remove",
                Some(Message::Remove(app.clone())),
            ));
        }
        card_shell(
            column![
                row![
                    app_icon(app.icon.clone()),
                    column![
                        text(app.name.clone())
                            .size(16)
                            .font(ui_semibold())
                            .color(TEXT_PRIMARY),
                        text(truncate(&app.description, 90))
                            .size(12)
                            .color(TEXT_MUTED),
                    ]
                    .spacing(4)
                    .width(Length::Fill)
                ]
                .spacing(12),
                row![source_badge(app.source.label()), installed_badge()],
                actions
            ]
            .spacing(12)
            .into(),
        )
    }

    fn view_updates(&self) -> Element<'_, Message> {
        let action = if self.updates.pending {
            primary_button("Update now", Some(Message::ApplyUpdates))
        } else {
            secondary_button("Check again", Some(Message::CheckUpdates))
        };
        column![
            text("Updates").size(26).font(ui_bold()).color(TEXT_PRIMARY),
            card_shell(
                column![
                    text(&self.updates.summary).size(16).color(TEXT_PRIMARY),
                    text(format!("Backend: {}", self.updates.backend))
                        .size(12)
                        .color(TEXT_MUTED),
                    row![
                        action,
                        secondary_button("Open updater", Some(Message::OpenUpdater))
                    ]
                    .spacing(8)
                ]
                .spacing(12)
                .into(),
            )
        ]
        .spacing(16)
        .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        column![
            text("Settings").size(26).font(ui_bold()).color(TEXT_PRIMARY),
            card_shell(
                column![
                    text(format!("Edition: {}", self.edition.label())).size(14).color(TEXT_SECONDARY),
                    text("Install and remove use one polkit prompt through dankos-pkg-helper.")
                        .size(14)
                        .color(TEXT_MUTED),
                    text("Layout follows CachyOS Package Installer. Credit: CachyOS and contributors, https://github.com/CachyOS/packageinstaller")
                        .size(12)
                        .color(TEXT_MUTED),
                    text("Interface icons: Lucide, https://lucide.dev")
                        .size(12)
                        .color(TEXT_MUTED),
                ]
                .spacing(8)
                .into(),
            )
        ]
        .spacing(16)
        .into()
    }

    fn view_appimage(&self) -> Element<'_, Message> {
        column![
            text("AppImage")
                .size(26)
                .font(ui_bold())
                .color(TEXT_PRIMARY),
            text_input("Path to a local .AppImage", &self.appimage_path)
                .on_input(Message::AppImagePath)
                .on_submit(Message::InstallAppImage)
                .padding(12),
            primary_button("Install AppImage", Some(Message::InstallAppImage)),
            self.view_installed()
        ]
        .spacing(16)
        .into()
    }
}

fn app_icon(path: Option<String>) -> Element<'static, Message> {
    if let Some(path) = path {
        if std::path::Path::new(&path).is_file() {
            return image(path)
                .width(Length::Fixed(52.0))
                .height(Length::Fixed(52.0))
                .into();
        }
    }
    container(lucide(icons::PACKAGE, 24.0, ACCENT))
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_| container::Style {
            background: Some(BG_RAISED.into()),
            ..Default::default()
        })
        .into()
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        format!("{}…", value.chars().take(max).collect::<String>())
    }
}

pub fn run(edition: Edition, initial_appimage: Option<String>) -> iced::Result {
    run_with_page(edition, initial_appimage, Page::Discover)
}

pub fn run_with_page(
    edition: Edition,
    initial_appimage: Option<String>,
    page: Page,
) -> iced::Result {
    iced::application(
        move || App::new(edition, page, initial_appimage.clone()),
        App::update,
        App::view,
    )
    .title(App::title)
    .theme(|_: &App| iced_theme())
    .window(chrome::window_settings(Size::new(1440.0, 900.0)))
    .font(dankos_design::fonts::INTER_REGULAR)
    .font(dankos_design::fonts::INTER_MEDIUM)
    .font(dankos_design::fonts::INTER_SEMIBOLD)
    .font(dankos_design::fonts::INTER_BOLD)
    .default_font(dankos_design::fonts::ui_font())
    .subscription(|_| iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size)))
    .run()
}
