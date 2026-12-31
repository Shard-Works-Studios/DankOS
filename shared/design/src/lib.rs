include!(concat!(env!("OUT_DIR"), "/tokens.rs"));

pub mod chrome;
pub mod contrast;
pub mod fonts;
pub mod icons;
pub mod widgets;

pub use generated::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn iced_theme() -> iced::Theme {
    iced::Theme::custom(
        "DankOS".to_string(),
        iced::theme::Palette {
            background: BG_BASE,
            text: TEXT_PRIMARY,
            primary: ACCENT,
            success: STATUS_OK,
            warning: STATUS_WARN,
            danger: STATUS_ERROR,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::contrast_ratio;

    #[test]
    fn tokens_match_spec() {
        assert_eq!(BG_BASE_HEX, "#070708");
        assert_eq!(BG_SIDEBAR_HEX, "#131314");
        assert_eq!(BG_RAISED_HEX, "#202021");
        assert_eq!(ACCENT_HEX, "#3CC8D2");
        assert_eq!(STATUS_WARN_HEX, "#FFB199");
        assert_eq!(STATUS_ERROR_HEX, "#FF8F85");
        assert_eq!(LAYOUT_SIDEBAR, 200.0);
        assert_eq!(RADIUS_HERO, 20.0);
    }

    #[test]
    fn text_contrast_meets_wcag() {
        assert!(contrast_ratio(TEXT_PRIMARY_HEX, BG_RAISED_HEX) >= 4.5);
        assert!(contrast_ratio(TEXT_MUTED_HEX, BG_RAISED_HEX) >= 4.5);
        assert!(contrast_ratio(ACCENT_HEX, BG_RAISED_HEX) >= 3.0);
        assert!(contrast_ratio(TEXT_PRIMARY_HEX, BG_BASE_HEX) >= 4.5);
        assert!(contrast_ratio(ON_ACCENT_HEX, ACCENT_HEX) >= 4.5);
        assert!(contrast_ratio(STATUS_ERROR_HEX, STATUS_ERRORBG_HEX) >= 4.5);
        assert!(contrast_ratio(BORDER_CONTROL_HEX, BG_RAISED_HEX) >= 3.0);
    }

    #[test]
    fn no_pink_or_gold_tokens() {
        let banned = [
            "#FFD700", "#FFC0CB", "#FF69B4", "#FF00FF", "#FFD1DC", "#F5C542",
        ];
        for hex in [
            BG_BASE_HEX,
            ACCENT_HEX,
            STATUS_WARN_HEX,
            STATUS_ERROR_HEX,
            STATUS_OK_HEX,
            STATUS_INFO_HEX,
        ] {
            assert!(!banned.iter().any(|b| b.eq_ignore_ascii_case(hex)));
        }
    }
}
