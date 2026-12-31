use crate::status::{apply_fix, collect_status, run_update, CheckItem, Health};
use dankos_design::chrome::{self, ChromeMessage};
use dankos_design::fonts::{ui_bold, ui_font, ui_semibold};
use dankos_design::icons::{self, lucide};
use dankos_design::widgets::{
    card_shell, empty_state, error_card, hero, nav_row, primary_button, search_bar,
    secondary_button, sidebar_width,
};
use dankos_design::*;
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length, Size, Task};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Apps,
    Gaming,
    System,
    Updates,
    Settings,
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Apps => "Apps",
            Self::Gaming => "Gaming",
            Self::System => "System",
            Self::Updates => "Updates",
            Self::Settings => "Settings",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "home" => Self::Home,
            "apps" => Self::Apps,
            "gaming" => Self::Gaming,
            "system" => Self::System,
            "updates" => Self::Updates,
            "settings" => Self::Settings,
            _ => return None,
        })
    }

    fn icon(self) -> &'static [u8] {
        match self {
            Self::Home => icons::HOUSE,
            Self::Apps => icons::GRID,
            Self::Gaming => icons::GAMEPAD,
            Self::System => icons::MONITOR,
            Self::Updates => icons::REFRESH,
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
    Refresh,
    StatusLoaded(Vec<CheckItem>),
    Fix(String),
    FixDone(Result<String, String>),
    Update,
    UpdateDone(Result<String, String>),
    OpenCheatSheet,
    WindowResized(Size),
}

struct WelcomeApp {
    page: Page,
    query: String,
    items: Vec<CheckItem>,
    busy: bool,
    error: Option<String>,
    status_line: String,
    maximized: bool,
    width: f32,
}

impl WelcomeApp {
    fn new(page: Page) -> (Self, Task<Message>) {
        let app = Self {
            page,
            query: String::new(),
            items: Vec::new(),
            busy: true,
            error: None,
            status_line: "Checking this install".to_string(),
            maximized: false,
            width: 1440.0,
        };
        (
            app,
            Task::perform(async { collect_status() }, Message::StatusLoaded),
        )
    }

    fn title(&self) -> String {
        "DankOS Welcome".to_string()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Chrome(chrome) => chrome::handle_chrome(chrome, &mut self.maximized),
            Message::Navigate(page) => {
                self.page = page;
                Task::none()
            }
            Message::SearchChanged(value) => {
                self.query = value;
                Task::none()
            }
            Message::ClearSearch => {
                self.query.clear();
                Task::none()
            }
            Message::Refresh => {
                self.busy = true;
                Task::perform(async { collect_status() }, Message::StatusLoaded)
            }
            Message::StatusLoaded(items) => {
                self.busy = false;
                let missing = items.iter().filter(|i| i.health != Health::Ready).count();
                self.status_line = if missing == 0 {
                    "Everything checked is ready.".to_string()
                } else {
                    format!("{missing} item(s) need attention.")
                };
                self.items = items;
                Task::none()
            }
            Message::Fix(id) => {
                self.busy = true;
                Task::perform(async move { apply_fix(&id) }, Message::FixDone)
            }
            Message::FixDone(result) => {
                self.busy = false;
                match result {
                    Ok(text) => {
                        self.status_line = if text.trim().is_empty() {
                            "Fix finished.".to_string()
                        } else {
                            text
                        };
                        self.error = None;
                    }
                    Err(err) => self.error = Some(err),
                }
                Task::perform(async { collect_status() }, Message::StatusLoaded)
            }
            Message::Update => {
                self.busy = true;
                Task::perform(async { run_update() }, Message::UpdateDone)
            }
            Message::UpdateDone(result) => {
                self.busy = false;
                match result {
                    Ok(text) => {
                        self.status_line = text;
                        self.error = None;
                    }
                    Err(err) => self.error = Some(err),
                }
                Task::none()
            }
            Message::OpenCheatSheet => {
                let _ = std::process::Command::new("xdg-open")
                    .arg("/usr/share/dankos/keybinds.txt")
                    .spawn();
                Task::none()
            }
            Message::WindowResized(size) => {
                self.width = size.width;
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let collapsed = self.width < 1100.0;
        let mut nav = column![].spacing(4);
        for page in [
            Page::Home,
            Page::Apps,
            Page::Gaming,
            Page::System,
            Page::Updates,
        ] {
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
            .spacing(8)
            .padding(12)
            .height(Length::Fill),
        )
        .width(Length::Fixed(sidebar_width(self.width)))
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(BG_SIDEBAR.into()),
            ..Default::default()
        });

        let search = search_bar(
            &self.query,
            "Search status and apps",
            Message::SearchChanged,
            Message::ClearSearch,
            Message::Refresh,
        );
        let body = match self.page {
            Page::Home => self.view_home(),
            Page::Settings => self.view_settings(),
            Page::Updates => self.view_updates(),
            other => self.view_group(other.label()),
        };
        let page_body = || match self.page {
            Page::Home => self.view_home(),
            Page::Settings => self.view_settings(),
            Page::Updates => self.view_updates(),
            other => self.view_group(other.label()),
        };
        let main = if let Some(err) = &self.error {
            column![
                search_bar(
                    &self.query,
                    "Search status and apps",
                    Message::SearchChanged,
                    Message::ClearSearch,
                    Message::Refresh,
                ),
                error_card(
                    "welcome",
                    "dankos-welcome",
                    "A fix or update failed",
                    err,
                    Message::Refresh
                ),
                page_body()
            ]
            .spacing(16)
            .padding(24)
            .width(Length::Fill)
        } else {
            column![search, page_body()]
                .spacing(24)
                .padding(24)
                .width(Length::Fill)
        };
        let _ = body;
        let framed = chrome::window_frame(
            column![
                chrome::title_bar(
                    lucide(icons::HOUSE, 32.0, ACCENT),
                    "Welcome",
                    self.page.label(),
                    self.maximized,
                    Message::Chrome,
                ),
                row![
                    sidebar,
                    container(scrollable(main))
                        .width(Length::Fill)
                        .height(Length::Fill)
                ]
                .height(Length::Fill)
            ]
            .into(),
            self.maximized,
        );
        chrome::resize_wrap(framed, self.maximized, Message::Chrome)
    }

    fn filtered(&self) -> Vec<&CheckItem> {
        let needle = self.query.trim().to_ascii_lowercase();
        self.items
            .iter()
            .filter(|item| {
                needle.is_empty()
                    || item.name.to_ascii_lowercase().contains(&needle)
                    || item.detail.to_ascii_lowercase().contains(&needle)
            })
            .collect()
    }

    fn view_home(&self) -> Element<'_, Message> {
        let logo = container(lucide(icons::HOUSE, 72.0, ACCENT))
            .width(Length::Fixed(88.0))
            .height(Length::Fixed(88.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);
        let mut col = column![
            hero(
                "Welcome to DankOS",
                "See what is installed, fix anything missing, and update the system.",
                "Update",
                Message::Update,
                logo.into(),
            ),
            text(&self.status_line).size(14).color(TEXT_SECONDARY),
        ]
        .spacing(24);
        let items = self.filtered();
        if items.is_empty() {
            col = col.push(empty_state(
                icons::SEARCH,
                "No matching status cards",
                "Clear the search to see the full setup list.",
                Some(("Clear search", Message::ClearSearch)),
            ));
        } else {
            for item in items {
                col = col.push(self.card(item));
            }
        }
        col.into()
    }

    fn view_group<'a>(&'a self, group: &'a str) -> Element<'a, Message> {
        let mut col = column![text(group).size(26).font(ui_bold()).color(TEXT_PRIMARY)].spacing(16);
        let items: Vec<&CheckItem> = self
            .filtered()
            .into_iter()
            .filter(|item| item.group == group || (group == "Apps" && item.group == "Apps"))
            .collect();
        if items.is_empty() {
            col = col.push(empty_state(
                icons::SEARCH,
                "Nothing in this section",
                "Clear the search or open Home.",
                Some(("Clear search", Message::ClearSearch)),
            ));
        } else {
            for item in items {
                col = col.push(self.card(item));
            }
        }
        col.into()
    }

    fn view_updates(&self) -> Element<'_, Message> {
        column![
            text("Updates").size(26).font(ui_bold()).color(TEXT_PRIMARY),
            card_shell(
                column![
                    text("DankOS updates go through the system updater.")
                        .size(14)
                        .color(TEXT_SECONDARY),
                    primary_button("Update", Some(Message::Update)),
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
                    text("Welcome opens on login until you dismiss it from this page.")
                        .size(14)
                        .color(TEXT_SECONDARY),
                    secondary_button("Open keybind cheat sheet", Some(Message::OpenCheatSheet)),
                    text("Inspired by CachyOS Hello. Credit: CachyOS, https://github.com/CachyOS/cachyos-welcome")
                        .size(12)
                        .color(TEXT_MUTED),
                    text("Interface icons: Lucide, https://lucide.dev").size(12).color(TEXT_MUTED),
                ]
                .spacing(8)
                .into(),
            )
        ]
        .spacing(16)
        .into()
    }

    fn card<'a>(&'a self, item: &'a CheckItem) -> Element<'a, Message> {
        let color = match item.health {
            Health::Ready => STATUS_OK,
            Health::Missing | Health::Broken => STATUS_WARN,
        };
        let mut body = column![
            row![
                text(&item.name)
                    .size(16)
                    .font(ui_semibold())
                    .color(TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                text(item.health.label()).size(12).color(color),
            ],
            text(&item.detail)
                .size(14)
                .font(ui_font())
                .color(TEXT_MUTED),
        ]
        .spacing(8);
        if item.id == "keybinds" {
            body = body.push(secondary_button(
                "Open cheat sheet",
                Some(Message::OpenCheatSheet),
            ));
        }
        if let Some(label) = &item.fix_label {
            body = body.push(primary_button(label, Some(Message::Fix(item.id.clone()))));
        }
        card_shell(body.into())
    }
}

pub fn run(page: Page) -> iced::Result {
    iced::application(
        move || WelcomeApp::new(page),
        WelcomeApp::update,
        WelcomeApp::view,
    )
    .title(WelcomeApp::title)
    .theme(|_: &WelcomeApp| iced_theme())
    .window(chrome::window_settings(Size::new(1440.0, 900.0)))
    .font(dankos_design::fonts::INTER_REGULAR)
    .font(dankos_design::fonts::INTER_MEDIUM)
    .font(dankos_design::fonts::INTER_SEMIBOLD)
    .font(dankos_design::fonts::INTER_BOLD)
    .default_font(dankos_design::fonts::ui_font())
    .subscription(|_| iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size)))
    .run()
}

#[allow(dead_code)]
fn _keep_color(c: Color) -> Color {
    c
}
