use crate::cheatsheet::{build_sheet, Sheet};
use crate::defaults::Defaults;
use crate::kconfig::Ini;
use crate::migrate::{migrate, Paths};
use crate::stamp::Stamp;
use crate::toggle::set_tiling;
use iced::theme::Palette;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Border, Color, Element, Length, Task, Theme};

const OBSIDIAN: Color = Color::from_rgb(7.0 / 255.0, 7.0 / 255.0, 8.0 / 255.0);
const SURFACE: Color = Color::from_rgb(19.0 / 255.0, 19.0 / 255.0, 20.0 / 255.0);
const SURFACE_ALT: Color = Color::from_rgb(32.0 / 255.0, 32.0 / 255.0, 33.0 / 255.0);
const BORDER: Color = Color::from_rgb(38.0 / 255.0, 38.0 / 255.0, 38.0 / 255.0);
const TEXT: Color = Color::from_rgb(250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0);
const MUTED: Color = Color::from_rgb(156.0 / 255.0, 163.0 / 255.0, 175.0 / 255.0);
const CYAN: Color = Color::from_rgb(60.0 / 255.0, 200.0 / 255.0, 210.0 / 255.0);

#[derive(Debug, Clone)]
enum Message {
    Close,
    ToggleTiling,
    Escape,
}

struct Overlay {
    sheet: Sheet,
    status: String,
}

impl Overlay {
    fn load() -> Self {
        let sheet = load_sheet().unwrap_or(Sheet {
            tiling: false,
            version: 0,
            rows: Vec::new(),
            conflicts: Vec::new(),
        });
        Self {
            sheet,
            status: "Generated from your current DankOS bind file.".to_string(),
        }
    }

    fn title(&self) -> String {
        "DankOS Shortcuts".to_string()
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "DankOS Spawn".to_string(),
            Palette {
                background: OBSIDIAN,
                text: TEXT,
                primary: CYAN,
                success: Color::from_rgb(
                    0x3D as f32 / 255.0,
                    0xDC as f32 / 255.0,
                    0x97 as f32 / 255.0,
                ),
                danger: Color::from_rgb(
                    0xFF as f32 / 255.0,
                    0x5C as f32 / 255.0,
                    0x7C as f32 / 255.0,
                ),
            },
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Close => iced::exit(),
            Message::ToggleTiling => {
                if let Ok(paths) = Paths::system() {
                    let next = !self.sheet.tiling;
                    match set_tiling(&paths, next) {
                        Ok(()) => {
                            self.sheet = load_sheet().unwrap_or(self.sheet.clone());
                            self.status =
                                format!("Tiling layer {}.", if next { "on" } else { "off" });
                        }
                        Err(err) => self.status = err,
                    }
                }
                Task::none()
            }
            Message::Escape => iced::exit(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        overlay_view(&self.sheet, &self.status, true)
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        iced::keyboard::on_key_press(|key, _| {
            if matches!(
                key,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
            ) {
                Some(Message::Escape)
            } else {
                None
            }
        })
    }
}

fn overlay_view<'a>(sheet: &'a Sheet, status: &'a str, interactive: bool) -> Element<'a, Message> {
    let header = container(
        row![
            column![
                text("DankOS Shortcuts").size(26).color(TEXT),
                text("Super+K  ·  generated from the live bind file")
                    .size(13)
                    .color(MUTED),
            ]
            .spacing(4),
            Space::with_width(Length::Fill),
            text(if sheet.tiling {
                "Tiling on"
            } else {
                "Tiling off"
            })
            .size(13)
            .color(CYAN),
        ]
        .align_y(Alignment::Center),
    )
    .padding([14, 18])
    .width(Length::Fill)
    .style(surface);

    let mut list = column![].spacing(6);
    for row_data in &sheet.rows {
        list = list.push(
            container(
                row![
                    text(&row_data.keys)
                        .size(14)
                        .color(CYAN)
                        .width(Length::Fixed(240.0)),
                    text(&row_data.label).size(14).color(TEXT),
                    Space::with_width(Length::Fill),
                    text(if row_data.custom { "custom" } else { "" })
                        .size(12)
                        .color(MUTED),
                ]
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(row_box),
        );
    }

    let mut conflicts = column![].spacing(4);
    if sheet.conflicts.is_empty() {
        conflicts = conflicts.push(text("No shortcut conflicts.").size(12).color(MUTED));
    } else {
        conflicts = conflicts.push(
            text("Kept your binds where a key was already taken:")
                .size(12)
                .color(MUTED),
        );
        for c in &sheet.conflicts {
            conflicts = conflicts.push(text(c).size(12).color(TEXT));
        }
    }

    let actions = row![
        button(text(if sheet.tiling {
            "Turn tiling off"
        } else {
            "Turn tiling on"
        }))
        .on_press_maybe(interactive.then_some(Message::ToggleTiling))
        .style(button::primary),
        button(text("Close"))
            .on_press_maybe(interactive.then_some(Message::Close))
            .style(button::secondary),
        Space::with_width(Length::Fill),
        text(status).size(12).color(MUTED),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![
            header,
            scrollable(list).height(Length::Fill),
            container(conflicts).padding(8).style(surface),
            actions,
            text("Omarchy hotkeys by DHH / basecamp  ·  Krohnkite by Eon S. Jeon, maintained fork by anametologin")
                .size(11)
                .color(MUTED),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(obsidian)
    .into()
}

fn surface(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn row_box(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE_ALT.into()),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

fn obsidian(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(OBSIDIAN.into()),
        ..Default::default()
    }
}

fn load_sheet() -> Result<Sheet, String> {
    let paths = Paths::system()?;
    let _ = migrate(&paths);
    let defaults = Defaults::load(&paths.defaults)?;
    let shortcuts = Ini::load(&paths.shortcuts).map_err(|e| e.to_string())?;
    let kwinrc = Ini::load(&paths.kwinrc).map_err(|e| e.to_string())?;
    let stamp = Stamp::load(&paths.stamp);
    Ok(build_sheet(&defaults, &shortcuts, &kwinrc, &stamp))
}

pub fn run_overlay() -> Result<(), String> {
    iced::application(Overlay::title, Overlay::update, Overlay::view)
        .theme(Overlay::theme)
        .subscription(Overlay::subscription)
        .window_size((760.0, 820.0))
        .run_with(|| (Overlay::load(), Task::none()))
        .map_err(|e| format!("overlay exited: {e}"))
}
