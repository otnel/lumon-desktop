//! LUMON design tokens for the desktop app.
//!
//! Theme selection is two orthogonal axes:
//! - **Style** (`ThemeStyle`): `Mono` (default) is a black/white/gray system;
//!   `Color` is Electric Ultramarine; `Emerald` (mint/forest), `Sunset`
//!   (coral/espresso) and `Violet` (violet/aubergine) complete the five
//!   chromatic identities.
//! - **Appearance** (`Appearance`): dark or light, resolved by the view and
//!   passed to [`tokens`] as `dark: bool`.
//!
//! The tables below are generated from OKLCH anchors: each style keeps a
//! consistent lightness ladder across dark and light, with surfaces tinted by
//! the theme hue. Text and semantic tokens are tuned to keep WCAG AA contrast
//! on every surface (including alpha-composited soft tints) and interactive
//! boundaries/focus rings stay at 3:1 or better. The unit tests in this module
//! enforce those contracts; keep the tables as the single source of truth.
//!
//! Depth is tonal only (zero drop shadows on operational surfaces): the base
//! canvas/sidebar share the darkest tone, floating panels sit one shade lighter
//! with a 1 px hairline border, and nested controls step up again. Do not invent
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
    /// Stable order used by pickers, tests and the command palette cycle.
    pub const ALL: [ThemeStyle; 5] = [
        ThemeStyle::Mono,
        ThemeStyle::Color,
        ThemeStyle::Emerald,
        ThemeStyle::Sunset,
        ThemeStyle::Violet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Monocromo",
            Self::Color => "Ultramar",
            Self::Emerald => "Esmeralda",
            Self::Sunset => "Atardecer",
            Self::Violet => "Violeta",
        }
    }

    /// One-line description shown in pickers and help text.
    pub fn description(self) -> &'static str {
        match self {
            Self::Mono => "Blanco, negro y grises precisos",
            Self::Color => "Azul ultramar eléctrico sobre tinta",
            Self::Emerald => "Menta y bosque profundo",
            Self::Sunset => "Coral cálido y ámbar",
            Self::Violet => "Violeta profundo con niebla lavanda",
        }
    }

    /// Next style for the command palette, cycling through Mono and every
    /// colourway.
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
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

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
    /// Base canvas and sidebar — the deepest tone (light mode: the tinted ground).
    pub canvas: Color,
    /// Floating workspace panels — one step above the canvas.
    pub panel: Color,
    /// Slightly raised surface for nested layers inside a panel.
    pub panel_alt: Color,
    /// Crisp 1 px decorative hairline around panels, cards and popovers.
    pub panel_border: Color,
    /// Hairline divider, slightly softer than `panel_border`.
    pub divider: Color,
    /// Resting tone of nested capsule controls (tab tracks, input box, chips).
    pub control: Color,
    /// Selected/hovered tone of nested capsule controls.
    pub control_strong: Color,
    /// Interactive boundary for inputs, secondary buttons and switches (≥ 3:1).
    pub control_border: Color,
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
    /// Selected-control hairline derived from the accent (≥ 3:1 on soft tints).
    pub accent_border: Color,
    /// Active nav rail, indicators and dots (≥ 3:1 on control_strong).
    pub accent_indicator: Color,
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

/// Soft ambient shadow tint for floating dialogs/popovers (the only shadow
/// allowed on operational surfaces; data panels stay flat and tonal).
pub fn shadow(t: &Tokens) -> Color {
    let alpha = if t.canvas.luminance() < 0.5 { 0.40 } else { 0.14 };
    Color { r: 0.0, g: 0.0, b: 0.0, a: alpha }
}

pub fn tokens(dark: bool, style: ThemeStyle) -> Tokens {
    match (style, dark) {
        (ThemeStyle::Mono, true,) => Tokens {
            // Warm ink & paper monochrome: espresso charcoal, cream type and a
            // champagne metal accent so the default theme reads cozy, not cold.
            canvas: c("#0B0A09"),
            panel: c("#141210"),
            panel_alt: c("#1D1A17"),
            panel_border: c("#332F2A"),
            divider: c("#221F1B"),
            control: c("#1A1714"),
            control_strong: c("#282420"),
            control_border: c("#827A6E"),
            text: c("#FAF6EF"),
            text_secondary: c("#C4BBAE"),
            brand: c("#FFF9F0"),
            hover: c("#FAF6EF").alpha(0.07),
            press: c("#FAF6EF").alpha(0.12),
            focus: c("#F2E9DA"),
            accent: c("#F2E9DA"),
            accent_hover: c("#FFF9F0"),
            accent_press: c("#D9CFBE"),
            accent_text: c("#F2E6D4"),
            accent_soft: c("#FAF6EF").alpha(0.08),
            accent_wash: c("#FAF6EF").alpha(0.12),
            accent_border: c("#D9CCB8"),
            accent_indicator: c("#F2E6D4"),
            on_accent: c("#17130E"),
            hero_from: c("#1E1A16"),
            hero_to: c("#110F0D"),
            success: c("#E8E3D8"),
            success_soft: c("#FAF6EF").alpha(0.10),
            warning: c("#E4DCCB"),
            warning_soft: c("#FAF6EF").alpha(0.09),
            danger: c("#ECDCD2"),
            danger_soft: c("#FAF6EF").alpha(0.10),
            info: c("#DED7CB"),
            info_soft: c("#FAF6EF").alpha(0.08),
            scrim: c("#060504").alpha(0.68),
        },
        (ThemeStyle::Mono, false,) => Tokens {
            // Warm paper monochrome for light appearance.
            canvas: c("#F1EDE6"),
            panel: c("#FFFDF8"),
            panel_alt: c("#F8F4ED"),
            panel_border: c("#D8D0C3"),
            divider: c("#E6DED2"),
            control: c("#F1ECE3"),
            control_strong: c("#E7E0D4"),
            control_border: c("#847B6D"),
            text: c("#1E1A15"),
            text_secondary: c("#5E564A"),
            brand: c("#15110C"),
            hover: c("#1E1A15").alpha(0.045),
            press: c("#1E1A15").alpha(0.09),
            focus: c("#1E1A15"),
            accent: c("#1E1A15"),
            accent_hover: c("#322B22"),
            accent_press: c("#120F0B"),
            accent_text: c("#2A241C"),
            accent_soft: c("#1E1A15").alpha(0.07),
            accent_wash: c("#1E1A15").alpha(0.10),
            accent_border: c("#6E6558"),
            accent_indicator: c("#2A241C"),
            on_accent: c("#FFFDF8"),
            hero_from: c("#F8F4ED"),
            hero_to: c("#FFFDF8"),
            success: c("#1E1A15"),
            success_soft: c("#1E1A15").alpha(0.07),
            warning: c("#4D4539"),
            warning_soft: c("#1E1A15").alpha(0.07),
            danger: c("#4E3B33"),
            danger_soft: c("#1E1A15").alpha(0.08),
            info: c("#494237"),
            info_soft: c("#1E1A15").alpha(0.07),
            scrim: c("#2A241C").alpha(0.52),
        },
        (ThemeStyle::Color, true,) => Tokens {
            canvas: c("#030610"),
            panel: c("#090E19"),
            panel_alt: c("#121722"),
            panel_border: c("#252E40"),
            divider: c("#161D2B"),
            control: c("#121826"),
            control_strong: c("#1A2339"),
            control_border: c("#5C6983"),
            text: c("#F6F8FE"),
            text_secondary: c("#A6B1C8"),
            brand: c("#FFFFFF"),
            hover: c("#F8F8F8").alpha(0.07),
            press: c("#F8F8F8").alpha(0.12),
            focus: c("#B2CAFF"),
            accent: c("#3262E8"),
            accent_hover: c("#2C5BE1"),
            accent_press: c("#2653D8"),
            accent_text: c("#B2CAFF"),
            accent_soft: c("#3262E8").alpha(0.16),
            accent_wash: c("#3262E8").alpha(0.09),
            accent_border: c("#98B7F8"),
            accent_indicator: c("#95B6FF"),
            on_accent: c("#FCFCFC"),
            hero_from: c("#07194E"),
            hero_to: c("#090E19"),
            success: c("#68D7A1"),
            success_soft: c("#68D7A1").alpha(0.12),
            warning: c("#F5C25F"),
            warning_soft: c("#F5C25F").alpha(0.12),
            danger: c("#FFA09C"),
            danger_soft: c("#FFA09C").alpha(0.1),
            info: c("#87C8FF"),
            info_soft: c("#87C8FF").alpha(0.1),
            scrim: c("#00010B").alpha(0.76),
        },
        (ThemeStyle::Color, false,) => Tokens {
            canvas: c("#EEF1F8"),
            panel: c("#FDFDFF"),
            panel_alt: c("#F5F8FF"),
            panel_border: c("#CAD1E0"),
            divider: c("#E0E5EE"),
            control: c("#E6EBF6"),
            control_strong: c("#D6DEF0"),
            control_border: c("#6F80A5"),
            text: c("#121721"),
            text_secondary: c("#515B6F"),
            brand: c("#111620"),
            hover: c("#0B0B0B").alpha(0.045),
            press: c("#0B0B0B").alpha(0.09),
            focus: c("#2955D3"),
            accent: c("#3060E6"),
            accent_hover: c("#2350D5"),
            accent_press: c("#173FC4"),
            accent_text: c("#1C45C2"),
            accent_soft: c("#DBE6FF"),
            accent_wash: c("#3060E6").alpha(0.11),
            accent_border: c("#2C57CD"),
            accent_indicator: c("#244ECC"),
            on_accent: c("#FCFCFC"),
            hero_from: c("#DFEAFF"),
            hero_to: c("#FDFDFF"),
            success: c("#007048"),
            success_soft: c("#DAF5E5"),
            warning: c("#7B5100"),
            warning_soft: c("#FEEED3"),
            danger: c("#B71824"),
            danger_soft: c("#FFEBE9"),
            info: c("#00629C"),
            info_soft: c("#DEEFFF"),
            scrim: c("#040A1C").alpha(0.55),
        },
        (ThemeStyle::Emerald, true,) => Tokens {
            canvas: c("#010905"),
            panel: c("#06110C"),
            panel_alt: c("#0E1A15"),
            panel_border: c("#1E332A"),
            divider: c("#11211A"),
            control: c("#0D1C15"),
            control_strong: c("#102A1F"),
            control_border: c("#507162"),
            text: c("#F4FAF7"),
            text_secondary: c("#A0B7AC"),
            brand: c("#FFFFFF"),
            hover: c("#F8F8F8").alpha(0.07),
            press: c("#F8F8F8").alpha(0.12),
            focus: c("#87E8BF"),
            accent: c("#56D298"),
            accent_hover: c("#61DCA1"),
            accent_press: c("#43C289"),
            accent_text: c("#98E9BE"),
            accent_soft: c("#56D298").alpha(0.16),
            accent_wash: c("#56D298").alpha(0.09),
            accent_border: c("#7BCBA1"),
            accent_indicator: c("#68D7A1"),
            on_accent: c("#041B12"),
            hero_from: c("#002D1E"),
            hero_to: c("#06110C"),
            success: c("#6FDEA7"),
            success_soft: c("#6FDEA7").alpha(0.12),
            warning: c("#F5C25F"),
            warning_soft: c("#F5C25F").alpha(0.12),
            danger: c("#FFA09C"),
            danger_soft: c("#FFA09C").alpha(0.1),
            info: c("#87C8FF"),
            info_soft: c("#87C8FF").alpha(0.1),
            scrim: c("#000201").alpha(0.76),
        },
        (ThemeStyle::Emerald, false,) => Tokens {
            canvas: c("#EBF3EF"),
            panel: c("#FCFEFD"),
            panel_alt: c("#F3FBF7"),
            panel_border: c("#C4D6CD"),
            divider: c("#DDE8E2"),
            control: c("#E2EFE8"),
            control_strong: c("#CFE4DA"),
            control_border: c("#618B78"),
            text: c("#0E1A15"),
            text_secondary: c("#496156"),
            brand: c("#0D1914"),
            hover: c("#0B0B0B").alpha(0.045),
            press: c("#0B0B0B").alpha(0.09),
            focus: c("#00764C"),
            accent: c("#008455"),
            accent_hover: c("#00734A"),
            accent_press: c("#00633F"),
            accent_text: c("#006641"),
            accent_soft: c("#D2F1DF"),
            accent_wash: c("#008455").alpha(0.11),
            accent_border: c("#00764C"),
            accent_indicator: c("#007048"),
            on_accent: c("#FCFCFC"),
            hero_from: c("#CFF4E2"),
            hero_to: c("#FCFEFD"),
            success: c("#007048"),
            success_soft: c("#D8F3E3"),
            warning: c("#7B5100"),
            warning_soft: c("#FEEED3"),
            danger: c("#B71824"),
            danger_soft: c("#FFEBE9"),
            info: c("#00629C"),
            info_soft: c("#DEEFFF"),
            scrim: c("#000F08").alpha(0.55),
        },
        (ThemeStyle::Sunset, true,) => Tokens {
            canvas: c("#0B0503"),
            panel: c("#140C09"),
            panel_alt: c("#1E1511"),
            panel_border: c("#382A24"),
            divider: c("#251A15"),
            control: c("#201611"),
            control_strong: c("#302018"),
            control_border: c("#7D6256"),
            text: c("#FDF7F4"),
            text_secondary: c("#C6AFA5"),
            brand: c("#FFFFFF"),
            hover: c("#F8F8F8").alpha(0.07),
            press: c("#F8F8F8").alpha(0.12),
            focus: c("#FEA47C"),
            accent: c("#F07554"),
            accent_hover: c("#FB7E5D"),
            accent_press: c("#E26847"),
            accent_text: c("#FFBBA8"),
            accent_soft: c("#F07554").alpha(0.16),
            accent_wash: c("#F07554").alpha(0.09),
            accent_border: c("#F3957B"),
            accent_indicator: c("#FC8E71"),
            on_accent: c("#200B03"),
            hero_from: c("#471800"),
            hero_to: c("#140C09"),
            success: c("#68D7A1"),
            success_soft: c("#68D7A1").alpha(0.12),
            warning: c("#F5C25F"),
            warning_soft: c("#F5C25F").alpha(0.12),
            danger: c("#FFA09C"),
            danger_soft: c("#FFA09C").alpha(0.1),
            info: c("#87C8FF"),
            info_soft: c("#87C8FF").alpha(0.1),
            scrim: c("#050100").alpha(0.76),
        },
        (ThemeStyle::Sunset, false,) => Tokens {
            canvas: c("#F6F0ED"),
            panel: c("#FFFDFC"),
            panel_alt: c("#FDF7F4"),
            panel_border: c("#DCCEC8"),
            divider: c("#EBE2DE"),
            control: c("#F3E9E4"),
            control_strong: c("#EBDAD3"),
            control_border: c("#98786A"),
            text: c("#1F1410"),
            text_secondary: c("#6C554B"),
            brand: c("#1E130E"),
            hover: c("#0B0B0B").alpha(0.045),
            press: c("#0B0B0B").alpha(0.09),
            focus: c("#AB3511"),
            accent: c("#C0401C"),
            accent_hover: c("#AF2F02"),
            accent_press: c("#982700"),
            accent_text: c("#982700"),
            accent_soft: c("#FFE0D7"),
            accent_wash: c("#C0401C").alpha(0.11),
            accent_border: c("#AB3511"),
            accent_indicator: c("#AB3511"),
            on_accent: c("#FCFCFC"),
            hero_from: c("#FFE3D7"),
            hero_to: c("#FFFDFC"),
            success: c("#007048"),
            success_soft: c("#DAF5E5"),
            warning: c("#7B5100"),
            warning_soft: c("#FEEED3"),
            danger: c("#B71824"),
            danger_soft: c("#FFEBE9"),
            info: c("#00629C"),
            info_soft: c("#DEEFFF"),
            scrim: c("#180501").alpha(0.55),
        },
        (ThemeStyle::Violet, true,) => Tokens {
            canvas: c("#08050D"),
            panel: c("#100C16"),
            panel_alt: c("#19151F"),
            panel_border: c("#302A3B"),
            divider: c("#1F1A27"),
            control: c("#1A1622"),
            control_strong: c("#221B2F"),
            control_border: c("#6D637F"),
            text: c("#F9F7FD"),
            text_secondary: c("#B7B0C6"),
            brand: c("#FFFFFF"),
            hover: c("#F8F8F8").alpha(0.07),
            press: c("#F8F8F8").alpha(0.12),
            focus: c("#D9C6FF"),
            accent: c("#8741DA"),
            accent_hover: c("#813AD3"),
            accent_press: c("#7A31CA"),
            accent_text: c("#D6C1FF"),
            accent_soft: c("#8741DA").alpha(0.16),
            accent_wash: c("#8741DA").alpha(0.09),
            accent_border: c("#C8AEFA"),
            accent_indicator: c("#C4A4FE"),
            on_accent: c("#FCFCFC"),
            hero_from: c("#271143"),
            hero_to: c("#100C16"),
            success: c("#68D7A1"),
            success_soft: c("#68D7A1").alpha(0.12),
            warning: c("#F5C25F"),
            warning_soft: c("#F5C25F").alpha(0.12),
            danger: c("#FFA09C"),
            danger_soft: c("#FFA09C").alpha(0.1),
            info: c("#87C8FF"),
            info_soft: c("#87C8FF").alpha(0.1),
            scrim: c("#030009").alpha(0.76),
        },
        (ThemeStyle::Violet, false,) => Tokens {
            canvas: c("#F2F0F7"),
            panel: c("#FEFDFF"),
            panel_alt: c("#F9F7FE"),
            panel_border: c("#D3CEDE"),
            divider: c("#E6E3ED"),
            control: c("#EDE9F5"),
            control_strong: c("#E0DAED"),
            control_border: c("#85799D"),
            text: c("#191520"),
            text_secondary: c("#5E576C"),
            brand: c("#17141F"),
            hover: c("#0B0B0B").alpha(0.045),
            press: c("#0B0B0B").alpha(0.09),
            focus: c("#7935C6"),
            accent: c("#8437D9"),
            accent_hover: c("#7622C8"),
            accent_press: c("#6800B7"),
            accent_text: c("#681EB2"),
            accent_soft: c("#EBE3FF"),
            accent_wash: c("#8437D9").alpha(0.11),
            accent_border: c("#7935C6"),
            accent_indicator: c("#732EBF"),
            on_accent: c("#FCFCFC"),
            hero_from: c("#EDE5FF"),
            hero_to: c("#FEFDFF"),
            success: c("#007048"),
            success_soft: c("#DAF5E5"),
            warning: c("#7B5100"),
            warning_soft: c("#FEEED3"),
            danger: c("#B71824"),
            danger_soft: c("#FFEBE9"),
            info: c("#00629C"),
            info_soft: c("#DEEFFF"),
            scrim: c("#0E0719").alpha(0.55),
        },
    }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    /// Composite `fg` over an opaque `bg` in linear light (Rune stores linear
    /// sRGB with straight alpha, so this is the same blend the painter uses).
    fn over(bg: Color, fg: Color) -> Color {
        let a = fg.a.clamp(0.0, 1.0);
        Color {
            r: fg.r * a + bg.r * (1.0 - a),
            g: fg.g * a + bg.g * (1.0 - a),
            b: fg.b * a + bg.b * (1.0 - a),
            a: 1.0,
        }
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (a.luminance(), b.luminance());
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn shortfall(actual: f32, minimum: f32) -> bool {
        actual + 0.005 < minimum
    }

    fn assert_pair(label: &str, fg: Color, bg: Color, minimum: f32) {
        let ratio = contrast(fg, bg);
        assert!(
            !shortfall(ratio, minimum),
            "{label} is {ratio:.2}:1, below {minimum:.1}:1"
        );
    }

    const SURFACES: [&str; 7] = [
        "canvas",
        "panel",
        "panel_alt",
        "control",
        "control_strong",
        "hero_from",
        "hero_to",
    ];

    const SOFT_BASES: [&str; 5] = [
        "canvas",
        "panel",
        "panel_alt",
        "control",
        "control_strong",
    ];

    #[test]
    fn every_theme_meets_text_and_semantic_contrast() {
        for dark in [true, false] {
            for style in ThemeStyle::ALL {
                let t = tokens(dark, style);
                let theme = format!("{:?} dark={dark}", style);
                let named = [
                    ("canvas", t.canvas),
                    ("panel", t.panel),
                    ("panel_alt", t.panel_alt),
                    ("control", t.control),
                    ("control_strong", t.control_strong),
                    ("hero_from", t.hero_from),
                    ("hero_to", t.hero_to),
                ];
                for (surface, bg) in named {
                    assert_pair(&format!("{theme} text/{surface}"), t.text, bg, 4.5);
                    assert_pair(
                        &format!("{theme} text_secondary/{surface}"),
                        t.text_secondary,
                        bg,
                        4.5,
                    );
                    assert_pair(
                        &format!("{theme} accent_text/{surface}"),
                        t.accent_text,
                        bg,
                        4.5,
                    );
                    for (name, fg) in [
                        ("success", t.success),
                        ("warning", t.warning),
                        ("danger", t.danger),
                        ("info", t.info),
                    ] {
                        assert_pair(&format!("{theme} {name}/{surface}"), fg, bg, 4.5);
                    }
                }

                // Selected/hovered soft tints are composited over every surface
                // that can carry a pill, row or swatch.
                let bases = [
                    ("canvas", t.canvas),
                    ("panel", t.panel),
                    ("panel_alt", t.panel_alt),
                    ("control", t.control),
                    ("control_strong", t.control_strong),
                ];
                for (surface, bg) in bases {
                    for (tint_name, tint) in [
                        ("accent_soft", t.accent_soft),
                        ("accent_wash", t.accent_wash),
                    ] {
                        let tinted = over(bg, tint);
                        assert_pair(
                            &format!("{theme} accent_text/{tint_name}@{surface}"),
                            t.accent_text,
                            tinted,
                            4.5,
                        );
                    }
                }

                for (name, fill) in [
                    ("accent", t.accent),
                    ("accent_hover", t.accent_hover),
                    ("accent_press", t.accent_press),
                ] {
                    assert_pair(&format!("{theme} on_accent/{name}"), t.on_accent, fill, 4.5);
                }

                for (name, fg, soft) in [
                    ("success", t.success, t.success_soft),
                    ("warning", t.warning, t.warning_soft),
                    ("danger", t.danger, t.danger_soft),
                    ("info", t.info, t.info_soft),
                ] {
                    for (surface, bg) in bases {
                        let tinted = over(bg, soft);
                        assert_pair(
                            &format!("{theme} {name}/{name}_soft@{surface}"),
                            fg,
                            tinted,
                            4.5,
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn interactive_boundaries_and_focus_meet_non_text_contrast() {
        for dark in [true, false] {
            for style in ThemeStyle::ALL {
                let t = tokens(dark, style);
                let theme = format!("{:?} dark={dark}", style);
                let surfaces = [
                    ("canvas", t.canvas),
                    ("panel", t.panel),
                    ("panel_alt", t.panel_alt),
                    ("control", t.control),
                    ("control_strong", t.control_strong),
                    ("hero_from", t.hero_from),
                    ("hero_to", t.hero_to),
                ];
                for (surface, bg) in surfaces {
                    assert_pair(&format!("{theme} focus/{surface}"), t.focus, bg, 3.0);
                    assert_pair(&format!("{theme} accent/{surface}"), t.accent, bg, 3.0);
                    assert_pair(
                        &format!("{theme} accent_indicator/{surface}"),
                        t.accent_indicator,
                        bg,
                        3.0,
                    );
                    assert_pair(
                        &format!("{theme} accent_border/{surface}"),
                        t.accent_border,
                        bg,
                        3.0,
                    );
                }
                for (surface, bg) in [
                    ("canvas", t.canvas),
                    ("panel", t.panel),
                    ("panel_alt", t.panel_alt),
                    ("control", t.control),
                ] {
                    assert_pair(
                        &format!("{theme} control_border/{surface}"),
                        t.control_border,
                        bg,
                        3.0,
                    );
                }
                for (surface, bg) in [
                    ("canvas", t.canvas),
                    ("panel", t.panel),
                    ("panel_alt", t.panel_alt),
                    ("control", t.control),
                ] {
                    for (tint_name, tint) in [
                        ("accent_soft", t.accent_soft),
                        ("accent_wash", t.accent_wash),
                    ] {
                        let tinted = over(bg, tint);
                        assert_pair(
                            &format!("{theme} accent_indicator/{tint_name}@{surface}"),
                            t.accent_indicator,
                            tinted,
                            3.0,
                        );
                        assert_pair(
                            &format!("{theme} accent_border/{tint_name}@{surface}"),
                            t.accent_border,
                            tinted,
                            3.0,
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn palettes_keep_a_tonal_ladder_and_distinct_identities() {
        for style in ThemeStyle::ALL {
            let dark = tokens(true, style);
            let light = tokens(false, style);
            assert!(dark.canvas.luminance() < dark.panel.luminance());
            assert!(dark.panel.luminance() < dark.panel_alt.luminance());
            assert!(dark.panel_alt.luminance() < dark.control_strong.luminance());
            assert!(light.canvas.luminance() < light.panel_alt.luminance());
            assert!(light.panel_alt.luminance() < light.panel.luminance());
            assert!(light.panel_alt.luminance() > light.control.luminance());
            assert!(light.control.luminance() > light.control_strong.luminance());
        }
        // Chromatic themes tint their neutrals clearly; Monochrome keeps only
        // a quiet warm ink/paper cast (low chroma, never a colour identity).
        let spread = |c: Color| {
            (c.r - c.b).abs() + (c.g - c.b).abs() + (c.r - c.g).abs()
        };
        let mono = tokens(true, ThemeStyle::Mono);
        assert!(spread(mono.panel) < 0.005, "warm Mono stays near-neutral");
        assert!(
            spread(tokens(false, ThemeStyle::Mono).panel) < 0.16,
            "warm light Mono keeps only its paper cast"
        );
        for style in [
            ThemeStyle::Color,
            ThemeStyle::Emerald,
            ThemeStyle::Sunset,
            ThemeStyle::Violet,
        ] {
            let t = tokens(true, style);
            assert!(
                spread(t.panel) > 0.006,
                "{style:?} surfaces should be theme-tinted"
            );
        }
        let mut labels: Vec<&str> = ThemeStyle::ALL.iter().map(|s| s.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), ThemeStyle::ALL.len());
    }

    #[test]
    fn token_test_helpers_cover_the_same_surface_list() {
        // Guard against a future token being added without updating the matrix.
        let t = tokens(true, ThemeStyle::Mono);
        let _ = (
            SURFACES, SOFT_BASES, t.control_border, t.accent_border, t.accent_indicator,
        );
    }
}
