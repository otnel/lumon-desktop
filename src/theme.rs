//! LUMON design tokens for the desktop app.
//!
//! Theme selection is two orthogonal axes:
//! - **Style** (`ThemeStyle`): `Mono` (default) is a black/white/gray system;
//!   `Color` is the additional Electric Ultramarine palette.
//! - **Appearance** (`Appearance`): dark or light, resolved by the view and
//!   passed to [`tokens`] as `dark: bool`.
//!
//! Depth is tonal only (zero shadows): the base canvas/sidebar share the
//! darkest tone, floating panels sit one shade lighter with a 1px hairline
//! border, and nested capsule controls step up again. Do not invent new
//! colours or sizes here — call sites name these tokens.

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
pub const SMALL_BOLD: TextStyle = TextStyle::new(11.5, 600.0).lh(15.0);
pub const NUMERIC: TextStyle = TextStyle::new(15.0, 700.0).lh(20.0);
pub const STAT: TextStyle = TextStyle::new(22.0, 700.0).lh(26.0).tracking(-0.3);
pub const STAT_CAPTION: TextStyle = TextStyle::new(11.0, 500.0).lh(14.0);
pub const PRICE_BADGE: TextStyle = TextStyle::new(13.5, 700.0).lh(18.0);
pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(21.0);
pub const CAPTION: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);

/// Visual style axis. `Mono` is the default monochrome system; `Color` opts
/// into the Electric Ultramarine palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeStyle {
    #[default]
    Mono,
    Color,
}

impl ThemeStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Monocromo",
            Self::Color => "Color",
        }
    }
}

/// Appearance axis, resolved by the view into `dark: bool` for [`tokens`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Sistema",
            Self::Light => "Claro",
            Self::Dark => "Oscuro",
        }
    }
}

pub struct Tokens {
    /// Base canvas and sidebar — the darkest tone (light mode: the tinted ground).
    pub canvas: Color,
    /// Floating workspace panels — one shade above the canvas.
    pub panel: Color,
    /// Slightly raised surface for nested layers inside a panel.
    pub panel_alt: Color,
    /// Crisp 1px hairline around panels and capsules.
    pub panel_border: Color,
    /// Hairline divider, slightly softer than `panel_border`.
    pub divider: Color,
    /// Resting tone of nested capsule controls (tab tracks, input box, chips).
    pub control: Color,
    /// Selected/hovered tone of nested capsule controls.
    pub control_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub brand: Color,
    pub hover: Color,
    pub press: Color,
    /// Focus ring colour — matches `accent`.
    pub focus: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    /// Accent at low alpha for subtle tinted surfaces (10% dark / 8% light).
    pub accent_wash: Color,
    pub on_accent: Color,
    /// Hero wash gradient endpoints (from → panel).
    pub hero_from: Color,
    pub hero_to: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub info: Color,
    pub info_soft: Color,
    pub scrim: Color,
}

fn c(value: &str) -> Color {
    hex(value).expect("valid hex token")
}

pub fn tokens(dark: bool, style: ThemeStyle) -> Tokens {
    match (style, dark) {
        (ThemeStyle::Mono, true) => Tokens {
            canvas: c("#0A0A0B"),
            panel: c("#141415"),
            panel_alt: c("#1A1A1D"),
            panel_border: c("#242427"),
            divider: c("#1E1E21"),
            control: c("#1C1C1E"),
            control_strong: c("#27272A"),
            text: c("#F5F5F5"),
            text_secondary: c("#A1A1A6"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.05),
            press: c("#FFFFFF").alpha(0.09),
            focus: c("#F5F5F5"),
            accent: c("#F5F5F5"),
            accent_hover: c("#FFFFFF"),
            accent_press: c("#D4D4D8"),
            accent_text: c("#F5F5F5"),
            accent_soft: c("#FFFFFF").alpha(0.08),
            accent_wash: c("#F5F5F5").alpha(0.10),
            on_accent: c("#0A0A0B"),
            hero_from: c("#1A1A1D"),
            hero_to: c("#141415"),
            success: c("#F5F5F5"),
            success_soft: c("#FFFFFF").alpha(0.10),
            warning: c("#D4D4D8"),
            warning_soft: c("#FFFFFF").alpha(0.08),
            danger: c("#E5E5E5"),
            danger_soft: c("#FFFFFF").alpha(0.10),
            info: c("#D4D4D8"),
            info_soft: c("#FFFFFF").alpha(0.08),
            scrim: c("#000000").alpha(0.65),
        },
        (ThemeStyle::Mono, false) => Tokens {
            canvas: c("#EFEFEF"),
            panel: c("#FFFFFF"),
            panel_alt: c("#F8F8FA"),
            panel_border: c("#E2E2E2"),
            divider: c("#EBEBEB"),
            control: c("#F4F4F4"),
            control_strong: c("#E8E8E8"),
            text: c("#0A0A0B"),
            text_secondary: c("#616161"),
            brand: c("#0A0A0B"),
            hover: c("#0A0A0B").alpha(0.04),
            press: c("#0A0A0B").alpha(0.08),
            focus: c("#0A0A0B"),
            accent: c("#0A0A0B"),
            accent_hover: c("#27272A"),
            accent_press: c("#000000"),
            accent_text: c("#0A0A0B"),
            accent_soft: c("#0A0A0B").alpha(0.06),
            accent_wash: c("#0A0A0B").alpha(0.08),
            on_accent: c("#FFFFFF"),
            hero_from: c("#FFFFFF"),
            hero_to: c("#FFFFFF"),
            success: c("#0A0A0B"),
            success_soft: c("#0A0A0B").alpha(0.06),
            warning: c("#52525B"),
            warning_soft: c("#0A0A0B").alpha(0.05),
            danger: c("#52525B"),
            danger_soft: c("#0A0A0B").alpha(0.07),
            info: c("#52525B"),
            info_soft: c("#0A0A0B").alpha(0.05),
            scrim: c("#0A0A0B").alpha(0.50),
        },
        (ThemeStyle::Color, true) => Tokens {
            canvas: c("#0C1020"),
            panel: c("#161B2E"),
            panel_alt: c("#1B2136"),
            panel_border: c("#2B3350"),
            divider: c("#232B44"),
            control: c("#1E2539"),
            control_strong: c("#2C3654"),
            text: c("#F5F5F0"),
            text_secondary: c("#BCC3D8"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.05),
            press: c("#FFFFFF").alpha(0.09),
            focus: c("#4166F5"),
            accent: c("#4166F5"),
            accent_hover: c("#5B7CFF"),
            accent_press: c("#3354DB"),
            accent_text: c("#A5B5FF"),
            accent_soft: c("#4166F5").alpha(0.18),
            accent_wash: c("#4166F5").alpha(0.10),
            on_accent: c("#FFFFFF"),
            hero_from: c("#1B2340"),
            hero_to: c("#161B2E"),
            success: c("#34D399"),
            success_soft: c("#34D399").alpha(0.14),
            warning: c("#F59E0B"),
            warning_soft: c("#F59E0B").alpha(0.14),
            danger: c("#F87171"),
            danger_soft: c("#F87171").alpha(0.14),
            info: c("#60A5FA"),
            info_soft: c("#60A5FA").alpha(0.14),
            scrim: c("#05070F").alpha(0.68),
        },
        (ThemeStyle::Color, false) => Tokens {
            canvas: c("#F4F5F8"),
            panel: c("#FFFFFF"),
            panel_alt: c("#F7F8FC"),
            panel_border: c("#D9DDE7"),
            divider: c("#E6E9F0"),
            control: c("#EEF0F6"),
            control_strong: c("#E2E7F8"),
            text: c("#111525"),
            text_secondary: c("#5D6374"),
            brand: c("#111525"),
            hover: c("#111525").alpha(0.04),
            press: c("#111525").alpha(0.08),
            focus: c("#4166F5"),
            accent: c("#4166F5"),
            accent_hover: c("#365BE3"),
            accent_press: c("#2B4CC4"),
            accent_text: c("#365BE3"),
            accent_soft: c("#E8EDFF"),
            accent_wash: c("#4166F5").alpha(0.08),
            on_accent: c("#FFFFFF"),
            hero_from: c("#EEF2FF"),
            hero_to: c("#FFFFFF"),
            success: c("#047857"),
            success_soft: c("#E6F5EE"),
            warning: c("#B45309"),
            warning_soft: c("#B45309").alpha(0.10),
            danger: c("#B91C1C"),
            danger_soft: c("#B91C1C").alpha(0.10),
            info: c("#2563EB"),
            info_soft: c("#2563EB").alpha(0.10),
            scrim: c("#0A0D18").alpha(0.55),
        },
    }
}
