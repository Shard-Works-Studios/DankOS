pub const INTER_REGULAR: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");
pub const INTER_MEDIUM: &[u8] = include_bytes!("../fonts/Inter-Medium.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../fonts/Inter-SemiBold.ttf");
pub const INTER_BOLD: &[u8] = include_bytes!("../fonts/Inter-Bold.ttf");
pub const MONO_REGULAR: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");
pub const MONO_BOLD: &[u8] = include_bytes!("../fonts/JetBrainsMono-Bold.ttf");

pub fn ui_font() -> iced::Font {
    iced::Font::with_name("Inter")
}

pub fn ui_medium() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name("Inter"),
        weight: iced::font::Weight::Medium,
        ..iced::Font::DEFAULT
    }
}

pub fn ui_semibold() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name("Inter"),
        weight: iced::font::Weight::Semibold,
        ..iced::Font::DEFAULT
    }
}

pub fn ui_bold() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name("Inter"),
        weight: iced::font::Weight::Bold,
        ..iced::Font::DEFAULT
    }
}

pub fn mono_font() -> iced::Font {
    iced::Font::with_name("JetBrains Mono")
}
