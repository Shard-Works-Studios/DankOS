use crate::fonts::{ui_bold, ui_font, ui_medium, ui_semibold};
use crate::icons::{self, lucide};
use crate::*;
use iced::widget::{button, column, container, row, text, text_input, tooltip, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

pub fn primary_button<'a, Message: Clone + 'a>(
    label: &'a str,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let mut btn = button(text(label).size(14).font(ui_semibold()).color(ON_ACCENT))
        .padding([12, 20])
        .height(Length::Fixed(LAYOUT_BUTTONMIN))
        .style(|_theme, status| {
            let bg = match status {
                button::Status::Hovered => ACCENT_HOVER,
                button::Status::Pressed => ACCENT_PRESSED,
                button::Status::Disabled => BG_RAISED,
                _ => ACCENT,
            };
            let fg = if matches!(status, button::Status::Disabled) {
                TEXT_MUTED
            } else {
                ON_ACCENT
            };
            button::Style {
                background: Some(bg.into()),
                text_color: fg,
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        });
    if let Some(msg) = msg {
        btn = btn.on_press(msg);
    }
    btn.into()
}

pub fn secondary_button<'a, Message: Clone + 'a>(
    label: &'a str,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let mut btn = button(text(label).size(14).font(ui_medium()).color(TEXT_PRIMARY))
        .padding([12, 16])
        .height(Length::Fixed(LAYOUT_BUTTONMIN))
        .style(|_theme, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => BG_RAISED,
                _ => BG_SURFACE,
            };
            button::Style {
                background: Some(bg.into()),
                text_color: TEXT_PRIMARY,
                border: Border {
                    color: BORDER_SUBTLE,
                    width: 1.0,
                    radius: RADIUS_CONTROL.into(),
                },
                ..button::Style::default()
            }
        });
    if let Some(msg) = msg {
        btn = btn.on_press(msg);
    }
    btn.into()
}

pub fn ghost_button<'a, Message: Clone + 'a>(label: &'a str, msg: Message) -> Element<'a, Message> {
    button(text(label).size(14).font(ui_medium()).color(TEXT_PRIMARY))
        .padding([12, 16])
        .height(Length::Fixed(LAYOUT_BUTTONMIN))
        .on_press(msg)
        .style(|_theme, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => BG_RAISED,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(bg.into()),
                text_color: TEXT_PRIMARY,
                border: Border {
                    radius: RADIUS_CONTROL.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        })
        .into()
}

pub fn search_bar<'a, Message: Clone + 'a>(
    value: &'a str,
    placeholder: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_clear: Message,
    on_submit: Message,
) -> Element<'a, Message> {
    let clear: Element<'a, Message> = if value.is_empty() {
        Space::new().width(Length::Fixed(0.0)).into()
    } else {
        button(lucide(icons::X, 16.0, TEXT_MUTED))
            .on_press(on_clear)
            .padding(8)
            .style(|_theme, _status| button::Style {
                background: None,
                text_color: TEXT_MUTED,
                ..button::Style::default()
            })
            .into()
    };
    container(
        row![
            lucide(icons::SEARCH, 20.0, TEXT_MUTED),
            text_input(placeholder, value)
                .on_input(on_input)
                .on_submit(on_submit)
                .padding(0)
                .size(14)
                .width(Length::Fill)
                .style(|_theme, _status| text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    icon: TEXT_MUTED,
                    placeholder: TEXT_MUTED,
                    value: TEXT_PRIMARY,
                    selection: ACCENT,
                }),
            clear
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([0, 16])
    .height(Length::Fixed(LAYOUT_SEARCH))
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(BG_RAISED.into()),
        border: Border {
            color: BORDER_CONTROL,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

pub fn hero<'a, Message: Clone + 'a>(
    title: &'a str,
    subtitle: &'a str,
    action: &'a str,
    action_msg: Message,
    logo: Element<'a, Message>,
) -> Element<'a, Message> {
    container(
        row![
            column![
                text(title).size(32).font(ui_bold()).color(TEXT_PRIMARY),
                text(subtitle)
                    .size(16)
                    .font(ui_font())
                    .color(TEXT_SECONDARY),
                primary_button(action, Some(action_msg)),
            ]
            .spacing(12)
            .width(Length::Fill),
            logo
        ]
        .align_y(Alignment::Center)
        .spacing(24),
    )
    .padding(32)
    .height(Length::Fixed(180.0))
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Gradient(
            iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2)
                .add_stop(0.0, BG_RAISED)
                .add_stop(1.0, BG_HEROEND)
                .into(),
        )),
        border: Border {
            radius: RADIUS_HERO.into(),
            color: BORDER_SUBTLE,
            width: 1.0,
        },
        ..container::Style::default()
    })
    .into()
}

pub fn section_heading<'a, Message: Clone + 'a>(
    title: &'a str,
    count: usize,
    show_all: Message,
) -> Element<'a, Message> {
    row![
        text(title).size(20).font(ui_bold()).color(TEXT_PRIMARY),
        Space::new().width(Length::Fill),
        button(
            text(format!("Show all {count}"))
                .size(12)
                .font(ui_medium())
                .color(TEXT_PRIMARY)
        )
        .padding([8, 12])
        .on_press(show_all)
        .style(|_theme, status| {
            let bg = if matches!(status, button::Status::Hovered) {
                BG_RAISED
            } else {
                BG_SURFACE
            };
            button::Style {
                background: Some(bg.into()),
                text_color: TEXT_PRIMARY,
                border: Border {
                    color: BORDER_SUBTLE,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..button::Style::default()
            }
        })
    ]
    .align_y(Alignment::Center)
    .into()
}

pub fn badge<'a, Message: 'a>(label: &'a str, fg: Color, bg: Color) -> Element<'a, Message> {
    container(text(label).size(12).font(ui_medium()).color(fg))
        .padding([4, 8])
        .style(move |_| container::Style {
            background: Some(bg.into()),
            border: Border {
                radius: RADIUS_SMALL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
}

pub fn source_badge<'a, Message: 'a>(label: &'a str) -> Element<'a, Message> {
    badge(label, TEXT_SECONDARY, BG_RAISED)
}

pub fn installed_badge<'a, Message: 'a>() -> Element<'a, Message> {
    badge(
        "Installed",
        STATUS_OK,
        Color::from_rgba(0.435, 0.839, 0.627, 0.16),
    )
}

pub fn nav_row<'a, Message: Clone + 'a>(
    icon: &'static [u8],
    label: &'a str,
    selected: bool,
    collapsed: bool,
    msg: Message,
) -> Element<'a, Message> {
    let icon_color = if selected { ACCENT } else { TEXT_SECONDARY };
    let label_color = if selected {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let content: Element<'a, Message> = if collapsed {
        container(lucide(icon, 20.0, icon_color))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    } else {
        row![
            lucide(icon, 20.0, icon_color),
            text(label).size(14).font(ui_medium()).color(label_color)
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    };
    let btn = button(content)
        .width(Length::Fill)
        .height(Length::Fixed(LAYOUT_NAVROW))
        .padding(if collapsed {
            Padding::from([0, 0])
        } else {
            Padding::from([0, 12])
        })
        .on_press(msg)
        .style(move |_theme, status| {
            let bg = if selected || matches!(status, button::Status::Hovered) {
                BG_RAISED
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(bg.into()),
                text_color: label_color,
                border: Border {
                    radius: 12.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        });
    if collapsed {
        tooltip(
            btn,
            text(label).size(12).color(TEXT_PRIMARY),
            tooltip::Position::Right,
        )
        .into()
    } else {
        btn.into()
    }
}

pub fn empty_state<'a, Message: Clone + 'a>(
    icon: &'static [u8],
    title: &'a str,
    body: &'a str,
    action: Option<(&'a str, Message)>,
) -> Element<'a, Message> {
    let mut col = column![
        container(lucide(icon, 24.0, ACCENT))
            .width(Length::Fixed(56.0))
            .height(Length::Fixed(56.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_| container::Style {
                background: Some(BG_RAISED.into()),
                border: Border {
                    radius: 16.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }),
        text(title).size(20).font(ui_bold()).color(TEXT_PRIMARY),
        text(body).size(14).font(ui_font()).color(TEXT_MUTED),
    ]
    .spacing(12)
    .align_x(Alignment::Center);
    if let Some((label, msg)) = action {
        col = col.push(primary_button(label, Some(msg)));
    }
    container(col)
        .width(Length::Fill)
        .padding(40)
        .align_x(Alignment::Center)
        .into()
}

pub fn error_card<'a, Message: Clone + 'a>(
    code: &'a str,
    source: &'a str,
    title: &'a str,
    body: &'a str,
    retry: Message,
) -> Element<'a, Message> {
    container(
        column![
            row![
                badge(code, STATUS_ERROR, STATUS_ERRORBG),
                source_badge(source),
            ]
            .spacing(8),
            text(title).size(16).font(ui_semibold()).color(TEXT_PRIMARY),
            text(body).size(14).font(ui_font()).color(TEXT_SECONDARY),
            primary_button("Retry", Some(retry)),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(STATUS_ERRORBG.into()),
        border: Border {
            color: STATUS_ERROR,
            width: 1.0,
            radius: RADIUS_CARD.into(),
        },
        ..container::Style::default()
    })
    .into()
}

pub fn card_shell<'a, Message: 'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(BG_SURFACE.into()),
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: RADIUS_CARD.into(),
            },
            ..container::Style::default()
        })
        .into()
}

pub fn grid_columns(width: f32) -> usize {
    if width >= 1280.0 {
        3
    } else if width >= 860.0 {
        2
    } else {
        1
    }
}

pub fn sidebar_width(window_width: f32) -> f32 {
    if window_width < 1100.0 {
        LAYOUT_SIDEBARRAIL
    } else {
        LAYOUT_SIDEBAR
    }
}
