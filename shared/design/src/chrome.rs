use crate::fonts::{ui_font, ui_semibold};
use crate::icons::{self, lucide};
use crate::*;
use iced::widget::{button, column, container, mouse_area, row, text, Space};
use iced::{window, Alignment, Border, Color, Element, Length, Task};

#[derive(Debug, Clone)]
pub enum ChromeMessage {
    Drag,
    Minimize,
    ToggleMaximize,
    Close,
    Resize(window::Direction),
    SystemMenu,
}

pub fn window_settings(size: iced::Size) -> window::Settings {
    window::Settings {
        size,
        decorations: false,
        transparent: true,
        resizable: true,
        ..window::Settings::default()
    }
}

pub fn handle_chrome<Message: Send + 'static>(
    message: ChromeMessage,
    maximized: &mut bool,
) -> Task<Message> {
    match message {
        ChromeMessage::Drag => window::oldest().then(|id| match id {
            Some(id) => window::drag(id),
            None => Task::none(),
        }),
        ChromeMessage::Minimize => window::oldest().then(|id| match id {
            Some(id) => window::minimize(id, true),
            None => Task::none(),
        }),
        ChromeMessage::ToggleMaximize => {
            *maximized = !*maximized;
            let next = *maximized;
            window::oldest().then(move |id| match id {
                Some(id) => window::maximize(id, next),
                None => Task::none(),
            })
        }
        ChromeMessage::Close => window::oldest().then(|id| match id {
            Some(id) => window::close(id),
            None => Task::none(),
        }),
        ChromeMessage::Resize(direction) => window::oldest().then(move |id| match id {
            Some(id) => window::drag_resize(id, direction),
            None => Task::none(),
        }),
        ChromeMessage::SystemMenu => window::oldest().then(|id| match id {
            Some(id) => window::show_system_menu(id),
            None => Task::none(),
        }),
    }
}

fn chrome_button<'a, Message: Clone + 'a>(
    icon: &'static [u8],
    hover: Color,
    icon_hover: Color,
    msg: Message,
    _label: &'a str,
) -> Element<'a, Message> {
    button(
        container(lucide(icon, 16.0, TEXT_PRIMARY))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(44.0))
    .height(Length::Fixed(40.0))
    .on_press(msg)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(if hovered {
                hover.into()
            } else {
                Color::TRANSPARENT.into()
            }),
            text_color: if hovered { icon_hover } else { TEXT_PRIMARY },
            border: Border {
                radius: 8.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    })
    .into()
}

pub fn title_bar<'a, Message: Clone + 'a>(
    app_icon: Element<'a, Message>,
    app_name: &'a str,
    page_name: &'a str,
    maximized: bool,
    map: impl Fn(ChromeMessage) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    let left = container(
        row![
            app_icon,
            text(app_name)
                .size(14)
                .font(ui_semibold())
                .color(TEXT_PRIMARY),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(LAYOUT_SIDEBAR))
    .padding([0, 16])
    .align_y(Alignment::Center)
    .height(Length::Fill);

    let page = mouse_area(
        container(
            text(page_name)
                .size(14)
                .font(ui_font())
                .color(TEXT_SECONDARY),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::Center)
        .padding([0, 16]),
    )
    .on_press(map(ChromeMessage::Drag))
    .on_double_click(map(ChromeMessage::ToggleMaximize))
    .on_right_press(map(ChromeMessage::SystemMenu));

    let max_icon = if maximized {
        icons::COPY
    } else {
        icons::SQUARE
    };
    let controls = row![
        chrome_button(
            icons::MINUS,
            BG_RAISED,
            TEXT_PRIMARY,
            map(ChromeMessage::Minimize),
            "Minimize"
        ),
        chrome_button(
            max_icon,
            BG_RAISED,
            TEXT_PRIMARY,
            map(ChromeMessage::ToggleMaximize),
            "Maximize"
        ),
        chrome_button(
            icons::X,
            STATUS_ERROR,
            ON_ACCENT,
            map(ChromeMessage::Close),
            "Close"
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .padding([0, 8]);

    container(row![left, page, controls].align_y(Alignment::Center))
        .height(Length::Fixed(LAYOUT_TITLEBAR))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(BG_SIDEBAR.into()),
            ..container::Style::default()
        })
        .into()
}

pub fn resize_wrap<'a, Message: Clone + 'a>(
    content: Element<'a, Message>,
    maximized: bool,
    map: impl Fn(ChromeMessage) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    if maximized {
        return content;
    }
    let edge = LAYOUT_RESIZEEDGE;
    let top = mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(edge)))
        .on_press(map(ChromeMessage::Resize(window::Direction::North)));
    let bottom = mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(edge)))
        .on_press(map(ChromeMessage::Resize(window::Direction::South)));
    let left = mouse_area(Space::new().width(Length::Fixed(edge)).height(Length::Fill))
        .on_press(map(ChromeMessage::Resize(window::Direction::West)));
    let right = mouse_area(Space::new().width(Length::Fixed(edge)).height(Length::Fill))
        .on_press(map(ChromeMessage::Resize(window::Direction::East)));

    iced::widget::stack![
        content,
        column![
            top,
            row![left, Space::new().width(Length::Fill), right].height(Length::Fill),
            bottom
        ]
        .width(Length::Fill)
        .height(Length::Fill)
    ]
    .into()
}

pub fn window_frame<'a, Message: 'a>(
    body: Element<'a, Message>,
    maximized: bool,
) -> Element<'a, Message> {
    let radius = if maximized { 0.0 } else { RADIUS_WINDOW };
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(BG_BASE.into()),
            border: Border {
                color: BORDER_SUBTLE,
                width: if maximized { 0.0 } else { 1.0 },
                radius: radius.into(),
            },
            ..container::Style::default()
        })
        .into()
}
