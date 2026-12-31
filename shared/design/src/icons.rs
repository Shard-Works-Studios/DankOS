use iced::widget::svg::{self, Handle};
use iced::widget::Svg;
use iced::{Color, Element, Length};

macro_rules! lucide {
    ($name:ident, $file:literal) => {
        pub const $name: &[u8] = include_bytes!(concat!("../lucide/", $file));
    };
}

lucide!(SEARCH, "search.svg");
lucide!(X, "x.svg");
lucide!(MINUS, "minus.svg");
lucide!(SQUARE, "square.svg");
lucide!(MAXIMIZE, "maximize-2.svg");
lucide!(SETTINGS, "settings.svg");
lucide!(COMPASS, "compass.svg");
lucide!(GRID, "layout-grid.svg");
lucide!(PACKAGE, "package.svg");
lucide!(REFRESH, "refresh-cw.svg");
lucide!(ARCHIVE, "archive.svg");
lucide!(BOXES, "boxes.svg");
lucide!(LAYERS, "layers.svg");
lucide!(IMAGE, "image.svg");
lucide!(HOUSE, "house.svg");
lucide!(GAMEPAD, "gamepad-2.svg");
lucide!(MONITOR, "monitor.svg");
lucide!(DOWNLOAD, "download.svg");
lucide!(CHECK, "check.svg");
lucide!(CIRCLE_CHECK, "circle-check.svg");
lucide!(COPY, "copy.svg");
lucide!(CPU, "cpu.svg");
lucide!(BOT, "bot.svg");
lucide!(APP_WINDOW, "app-window.svg");
lucide!(PANEL_LEFT, "panel-left.svg");
lucide!(LOADER, "loader-circle.svg");
lucide!(PLAY, "play.svg");
lucide!(TRASH, "trash-2.svg");
lucide!(WRENCH, "wrench.svg");
lucide!(SHIELD, "shield.svg");
lucide!(KEYBOARD, "keyboard.svg");
lucide!(CHEVRON_RIGHT, "chevron-right.svg");
lucide!(CHEVRON_DOWN, "chevron-down.svg");
lucide!(CIRCLE_ALERT, "circle-alert.svg");
lucide!(TRIANGLE_ALERT, "triangle-alert.svg");
lucide!(INFO, "info.svg");
lucide!(FOLDER, "folder.svg");
lucide!(EXTERNAL, "external-link.svg");
lucide!(PLUS, "plus.svg");
lucide!(ROTATE, "rotate-ccw.svg");
lucide!(CIRCLE_X, "circle-x.svg");
lucide!(PAUSE, "pause.svg");
lucide!(TERMINAL, "terminal.svg");
lucide!(MENU, "menu.svg");
lucide!(HARD_DRIVE, "hard-drive.svg");
lucide!(MESSAGE, "message-square.svg");

pub fn lucide<'a, Message: 'a>(
    bytes: &'static [u8],
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    Svg::new(Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}
