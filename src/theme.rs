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
pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(21.0);
pub const CAPTION: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);

/// Visual style axis. `Mono` is the default monochrome system; the remaining
/// variants opt into a chromatic palette: Ultramarine (`Color`), Emerald,
/// Sunset and Violet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeStyle {
    #[default]
    Mono,
    Color,
    Emerald,
    Sunset,
    Violet,
}

impl ThemeStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Monocromo",
            Self::Color => "Ultramar",
            Self::Emerald => "Esmeralda",
            Self::Sunset => "Atardecer",
            Self::Violet => "Violeta",
        }
    }

    /// Next chromatic style for the command palette, cycling through Mono and
    /// every colourway.
    pub fn next(self) -> Self {
        match self {
            Self::Mono => Self::Color,
            Self::Color => Self::Emerald,
            Self::Emerald => Self::Sunset,
            Self::Sunset => Self::Violet,
            Self::Violet => Self::Mono,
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

#[derive(Clone, Copy)]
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
    pub focus: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub accent_wash: Color,
    pub on_accent: Color,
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
            canvas: c("#070B16"),
            panel: c("#10172A"),
            panel_alt: c("#151E35"),
            panel_border: c("#273355"),
            divider: c("#1D2842"),
            control: c("#18223A"),
            control_strong: c("#243457"),
            text: c("#F6F8FF"),
            text_secondary: c("#A7B4D4"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.06),
            press: c("#FFFFFF").alpha(0.10),
            focus: c("#C2CEFF"),
            accent: c("#4166F5"),
            accent_hover: c("#395DE6"),
            accent_press: c("#3554D9"),
            accent_text: c("#C2CEFF"),
            accent_soft: c("#4166F5").alpha(0.22),
            accent_wash: c("#4166F5").alpha(0.14),
            on_accent: c("#FFFFFF"),
            hero_from: c("#1C2B55"),
            hero_to: c("#10172A"),
            success: c("#45D6A0"),
            success_soft: c("#45D6A0").alpha(0.16),
            warning: c("#F7B955"),
            warning_soft: c("#F7B955").alpha(0.16),
            danger: c("#FF7D8A"),
            danger_soft: c("#FF7D8A").alpha(0.16),
            info: c("#6BB6FF"),
            info_soft: c("#6BB6FF").alpha(0.16),
            scrim: c("#030611").alpha(0.72),
        },
        (ThemeStyle::Emerald, true) => Tokens {
            canvas: c("#06120F"),
            panel: c("#0C1E19"),
            panel_alt: c("#112720"),
            panel_border: c("#25453A"),
            divider: c("#19352C"),
            control: c("#10261F"),
            control_strong: c("#1B3B31"),
            text: c("#F3FFF9"),
            text_secondary: c("#A7C6B9"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.06),
            press: c("#FFFFFF").alpha(0.10),
            focus: c("#34D399"),
            accent: c("#34D399"),
            accent_hover: c("#5BE0AF"),
            accent_press: c("#22B985"),
            accent_text: c("#A7F3D0"),
            accent_soft: c("#34D399").alpha(0.20),
            accent_wash: c("#34D399").alpha(0.12),
            on_accent: c("#042016"),
            hero_from: c("#103B30"),
            hero_to: c("#0C1E19"),
            success: c("#4ADE9E"),
            success_soft: c("#4ADE9E").alpha(0.16),
            warning: c("#F5C451"),
            warning_soft: c("#F5C451").alpha(0.16),
            danger: c("#FF8A80"),
            danger_soft: c("#FF8A80").alpha(0.16),
            info: c("#6CC7FF"),
            info_soft: c("#6CC7FF").alpha(0.16),
            scrim: c("#020806").alpha(0.72),
        },
        (ThemeStyle::Emerald, false) => Tokens {
            canvas: c("#EEF6F2"),
            panel: c("#FFFFFF"),
            panel_alt: c("#F5FBF8"),
            panel_border: c("#D2E4DB"),
            divider: c("#E0EEE7"),
            control: c("#E7F3ED"),
            control_strong: c("#D7EAE1"),
            text: c("#0A1F18"),
            text_secondary: c("#4F6B60"),
            brand: c("#0A1F18"),
            hover: c("#0A1F18").alpha(0.04),
            press: c("#0A1F18").alpha(0.08),
            focus: c("#087F5B"),
            accent: c("#087F5B"),
            accent_hover: c("#076C4D"),
            accent_press: c("#065F44"),
            accent_text: c("#087A59"),
            accent_soft: c("#DFF5EC"),
            accent_wash: c("#087F5B").alpha(0.10),
            on_accent: c("#FFFFFF"),
            hero_from: c("#DDF4EA"),
            hero_to: c("#FFFFFF"),
            success: c("#0A7D63"),
            success_soft: c("#E2F5F0"),
            warning: c("#B45A00"),
            warning_soft: c("#FFF0DC"),
            danger: c("#C92A3D"),
            danger_soft: c("#FDE8EB"),
            info: c("#1F63CC"),
            info_soft: c("#E4EEFF"),
            scrim: c("#06120F").alpha(0.55),
        },
        (ThemeStyle::Sunset, true) => Tokens {
            canvas: c("#140C0B"),
            panel: c("#211513"),
            panel_alt: c("#2A1B18"),
            panel_border: c("#493128"),
            divider: c("#35231E"),
            control: c("#281A17"),
            control_strong: c("#3D2923"),
            text: c("#FFF6F2"),
            text_secondary: c("#D2B8AE"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.06),
            press: c("#FFFFFF").alpha(0.10),
            focus: c("#FF7A59"),
            accent: c("#FF7A59"),
            accent_hover: c("#FF957A"),
            accent_press: c("#F06645"),
            accent_text: c("#FFC2B3"),
            accent_soft: c("#FF7A59").alpha(0.20),
            accent_wash: c("#FF7A59").alpha(0.12),
            on_accent: c("#1A0A05"),
            hero_from: c("#4A2118"),
            hero_to: c("#211513"),
            success: c("#58D69B"),
            success_soft: c("#58D69B").alpha(0.16),
            warning: c("#F7C04A"),
            warning_soft: c("#F7C04A").alpha(0.16),
            danger: c("#FF6B6B"),
            danger_soft: c("#FF6B6B").alpha(0.16),
            info: c("#7CC8FF"),
            info_soft: c("#7CC8FF").alpha(0.16),
            scrim: c("#0A0504").alpha(0.72),
        },
        (ThemeStyle::Sunset, false) => Tokens {
            canvas: c("#FBF2EE"),
            panel: c("#FFFFFF"),
            panel_alt: c("#FEF8F5"),
            panel_border: c("#EBD8D0"),
            divider: c("#F2E5DF"),
            control: c("#F7ECE7"),
            control_strong: c("#EFDCD4"),
            text: c("#21100B"),
            text_secondary: c("#73594F"),
            brand: c("#21100B"),
            hover: c("#21100B").alpha(0.04),
            press: c("#21100B").alpha(0.08),
            focus: c("#C2410C"),
            accent: c("#C2410C"),
            accent_hover: c("#A8370A"),
            accent_press: c("#8F2E08"),
            accent_text: c("#B23A0A"),
            accent_soft: c("#FCE7DD"),
            accent_wash: c("#C2410C").alpha(0.10),
            on_accent: c("#FFFFFF"),
            hero_from: c("#FDE7DC"),
            hero_to: c("#FFFFFF"),
            success: c("#0A7D63"),
            success_soft: c("#E2F5F0"),
            warning: c("#B45309"),
            warning_soft: c("#FFF0DC"),
            danger: c("#C92A3D"),
            danger_soft: c("#FDE8EB"),
            info: c("#1F63CC"),
            info_soft: c("#E4EEFF"),
            scrim: c("#21100B").alpha(0.55),
        },
        (ThemeStyle::Violet, true) => Tokens {
            canvas: c("#0C0716"),
            panel: c("#171027"),
            panel_alt: c("#1E1533"),
            panel_border: c("#352650"),
            divider: c("#281B40"),
            control: c("#211638"),
            control_strong: c("#322351"),
            text: c("#F8F5FF"),
            text_secondary: c("#B8A9D4"),
            brand: c("#FFFFFF"),
            hover: c("#FFFFFF").alpha(0.06),
            press: c("#FFFFFF").alpha(0.10),
            focus: c("#D8C8FF"),
            accent: c("#7C3AED"),
            accent_hover: c("#7132DB"),
            accent_press: c("#6A2ED4"),
            accent_text: c("#D8C8FF"),
            accent_soft: c("#8B5CF6").alpha(0.22),
            accent_wash: c("#8B5CF6").alpha(0.14),
            on_accent: c("#FFFFFF"),
            hero_from: c("#2D1B52"),
            hero_to: c("#171027"),
            success: c("#4ADEA0"),
            success_soft: c("#4ADEA0").alpha(0.16),
            warning: c("#F6C453"),
            warning_soft: c("#F6C453").alpha(0.16),
            danger: c("#FF7A90"),
            danger_soft: c("#FF7A90").alpha(0.16),
            info: c("#7CB8FF"),
            info_soft: c("#7CB8FF").alpha(0.16),
            scrim: c("#05030B").alpha(0.72),
        },
        (ThemeStyle::Violet, false) => Tokens {
            canvas: c("#F5F2FB"),
            panel: c("#FFFFFF"),
            panel_alt: c("#FAF8FE"),
            panel_border: c("#E0D7F0"),
            divider: c("#ECE5F5"),
            control: c("#F0EAF9"),
            control_strong: c("#E4D9F5"),
            text: c("#160B26"),
            text_secondary: c("#655478"),
            brand: c("#160B26"),
            hover: c("#160B26").alpha(0.04),
            press: c("#160B26").alpha(0.08),
            focus: c("#7C3AED"),
            accent: c("#7C3AED"),
            accent_hover: c("#6D28D9"),
            accent_press: c("#5B21B6"),
            accent_text: c("#6D28D9"),
            accent_soft: c("#EEE5FF"),
            accent_wash: c("#7C3AED").alpha(0.10),
            on_accent: c("#FFFFFF"),
            hero_from: c("#EEE2FF"),
            hero_to: c("#FFFFFF"),
            success: c("#0A7D63"),
            success_soft: c("#E2F5F0"),
            warning: c("#B45309"),
            warning_soft: c("#FFF0DC"),
            danger: c("#C92A3D"),
            danger_soft: c("#FDE8EB"),
            info: c("#1F63CC"),
            info_soft: c("#E4EEFF"),
            scrim: c("#160B26").alpha(0.55),
        },
        (ThemeStyle::Color, false) => Tokens {
            canvas: c("#EEF2FA"),
            panel: c("#FFFFFF"),
            panel_alt: c("#F6F8FE"),
            panel_border: c("#D3DBEC"),
            divider: c("#E3E8F4"),
            control: c("#E8EDF8"),
            control_strong: c("#DAE3F7"),
            text: c("#0C1222"),
            text_secondary: c("#54607B"),
            brand: c("#0C1222"),
            hover: c("#0C1222").alpha(0.04),
            press: c("#0C1222").alpha(0.08),
            focus: c("#4166F5"),
            accent: c("#4166F5"),
            accent_hover: c("#3257EA"),
            accent_press: c("#2747C7"),
            accent_text: c("#2F53DD"),
            accent_soft: c("#E1E9FF"),
            accent_wash: c("#4166F5").alpha(0.10),
            on_accent: c("#FFFFFF"),
            hero_from: c("#E6ECFF"),
            hero_to: c("#FFFFFF"),
            success: c("#0A7D63"),
            success_soft: c("#E2F5F0"),
            warning: c("#B45A00"),
            warning_soft: c("#FFF0DC"),
            danger: c("#C92A3D"),
            danger_soft: c("#FDE8EB"),
            info: c("#1F63CC"),
            info_soft: c("#E4EEFF"),
            scrim: c("#070B16").alpha(0.55),
        },
    }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (a.luminance(), b.luminance());
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn accent_text_pairs_meet_contrast_in_every_theme() {
        for dark in [true, false] {
            for style in [
                ThemeStyle::Mono,
                ThemeStyle::Color,
                ThemeStyle::Emerald,
                ThemeStyle::Sunset,
                ThemeStyle::Violet,
            ] {
                let t = tokens(dark, style);
                for fill in [t.accent, t.accent_hover, t.accent_press] {
                    let ratio = contrast(fill, t.on_accent);
                    assert!(ratio >= 4.5, "button {style:?} dark={dark} is {ratio:.2}:1");
                }
                for bg in [t.canvas, t.panel, t.control] {
                    assert!(contrast(t.text, bg) >= 4.5);
                    assert!(contrast(t.text_secondary, bg) >= 4.5, "caption {style:?} dark={dark}");
                    assert!(contrast(t.focus, bg) >= 3.0, "focus {style:?} dark={dark}");
                }
            }
        }
    }
}
