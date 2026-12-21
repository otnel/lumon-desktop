//! LUMON design tokens for the desktop app.
//!
//! Electric Ultramarine accent on a calm neutral ground, with paired dark and
//! light themes. Depth is tonal only (zero shadows): the base canvas/sidebar
//! share the darkest tone, floating panels sit one shade lighter with a 1px
//! hairline border, and nested capsule controls step up again. Do not invent
//! new colours or sizes here — call sites name these tokens.

use rune::{Color, TextStyle, hex};

pub const DISPLAY: TextStyle = TextStyle::new(34.0, 700.0).lh(37.0).tracking(-0.8);
pub const EYEBROW: TextStyle = TextStyle::new(11.0, 700.0).lh(14.0).tracking(1.3);
pub const PANEL_TITLE: TextStyle = TextStyle::new(15.0, 600.0).lh(20.0).tracking(-0.1);
pub const CARD_TITLE: TextStyle = TextStyle::new(14.0, 600.0).lh(19.0);
pub const PRICE: TextStyle = TextStyle::new(15.0, 700.0).lh(20.0).tracking(-0.2);
pub const PRICE_LG: TextStyle = TextStyle::new(20.0, 700.0).lh(24.0).tracking(-0.3);
pub const PRODUCT_TITLE: TextStyle = TextStyle::new(22.0, 700.0).lh(27.0).tracking(-0.3);
pub const BUTTON: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);
pub const SECTION_TITLE: TextStyle = TextStyle::new(17.0, 600.0).lh(24.0).tracking(-0.15);
pub const TAB_LABEL: TextStyle = TextStyle::new(13.0, 500.0).lh(18.0);
pub const NAV_LABEL: TextStyle = TextStyle::new(14.0, 500.0).lh(20.0);
pub const CHIP_TITLE: TextStyle = TextStyle::new(13.0, 500.0).lh(17.0);
pub const CHIP_SUB: TextStyle = TextStyle::new(11.5, 500.0).lh(15.0);
pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(21.0);
pub const CAPTION: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);

pub struct Tokens {
    /// Base canvas and sidebar — the darkest tone (light mode: the tinted ground).
    pub canvas: Color,
    /// Floating workspace panels — one shade above the canvas.
    pub panel: Color,
    /// Crisp 1px hairline around panels and capsules.
    pub panel_border: Color,
    /// Resting tone of nested capsule controls (tab tracks, input box, chips).
    pub control: Color,
    /// Selected/hovered tone of nested capsule controls.
    pub control_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub brand: Color,
    pub hover: Color,
    pub press: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub on_accent: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub danger: Color,
    pub scrim: Color,
}

fn c(value: &str) -> Color {
    hex(value).expect("valid hex token")
}

pub fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens {
            canvas: c("#0C1020"),
            panel: c("#161B2E"),
            panel_border: c("#2B3350"),
            control: c("#1E2539"),
            control_strong: c("#2C3654"),
            text: c("#F5F5F0"),
            text_secondary: c("#BCC3D8"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.05),
            press: c("#FFFFFF").alpha(0.09),
            accent: c("#4166F5"),
            accent_hover: c("#5B7CFF"),
            accent_press: c("#3354DB"),
            accent_text: c("#A5B5FF"),
            accent_soft: c("#4166F5").alpha(0.18),
            on_accent: c("#FFFFFF"),
            success: c("#34D399"),
            success_soft: c("#34D399").alpha(0.14),
            warning: c("#F59E0B"),
            danger: c("#F87171"),
            scrim: c("#05070F").alpha(0.68),
        }
    } else {
        Tokens {
            canvas: c("#F4F5F8"),
            panel: c("#FFFFFF"),
            panel_border: c("#D9DDE7"),
            control: c("#EEF0F6"),
            control_strong: c("#E2E7F8"),
            text: c("#111525"),
            text_secondary: c("#5D6374"),
            brand: c("#111525"),
            hover: c("#111525").alpha(0.04),
            press: c("#111525").alpha(0.08),
            accent: c("#4166F5"),
            accent_hover: c("#365BE3"),
            accent_press: c("#2B4CC4"),
            accent_text: c("#365BE3"),
            accent_soft: c("#E8EDFF"),
            on_accent: c("#FFFFFF"),
            success: c("#047857"),
            success_soft: c("#E6F5EE"),
            warning: c("#B45309"),
            danger: c("#B91C1C"),
            scrim: c("#0A0D18").alpha(0.55),
        }
    }
}
