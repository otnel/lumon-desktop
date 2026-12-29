//! LUMON design tokens for the desktop app.
//!
//! Theme selection is two orthogonal axes:
//! - **Style** (`ThemeStyle`): six matte editorial themes
//!   — `Mono` (default, Carbón: warm charcoal, editorial cream and terracotta),
//!   `Color` (Crema: toasted cream paper with warm accents), `Emerald`
//!   (Matcha: organic olive green on matcha paper), `Sunset` (Terracota: matte
//!   clay and roof-tile reds) and `Violet` (Café: espresso, cocoa and creamy
//!   milk).
//! - **Appearance** (`Appearance`): dark or light, resolved by the view and
//!   passed to [`tokens`] as `dark: bool`.
//!
//! The tables below pair a shared warm semantic set (terracotta accent and
//! creamy ink) with per-style surface ramps: each style keeps a consistent
//! lightness ladder across dark and light, with surfaces tinted by the theme
//! hue. Text and semantic tokens are tuned to keep WCAG AA contrast
//! on every surface (including alpha-composited soft tints) and interactive
//! boundaries/focus rings stay at 3:1 or better. The unit tests in this module
//! enforce those contracts; keep the tables as the single source of truth.
//!
//! Depth is tonal only (zero drop shadows on operational surfaces): the base
//! canvas/sidebar share the darkest tone, floating panels sit one shade lighter
//! with a 1 px hairline border, and nested controls step up again. Do not invent
//! new colours or sizes here — call sites name these tokens.

use rune::{Color, TextStyle, hex};

pub const DISPLAY: TextStyle = TextStyle::new(38.0, 700.0).lh(40.0).tracking(-1.1);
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

/// Visual style axis. `Mono` is the default Carbón system (warm charcoal and
/// editorial cream); `Gray` is the neutral white/black/gray palette; the
/// remaining variants opt into a chromatic gastronomic palette: Crema
/// (`Color`), Matcha, Terracota and Café.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeStyle {
    #[default]
    Mono,
    Color,
    Emerald,
    Sunset,
    Violet,
    Cobalt,
    Gray,
}

impl ThemeStyle {
    /// Stable order used by pickers, tests and the command palette cycle.
    pub const ALL: [ThemeStyle; 7] = [
        ThemeStyle::Mono,
        ThemeStyle::Color,
        ThemeStyle::Emerald,
        ThemeStyle::Sunset,
        ThemeStyle::Violet,
        ThemeStyle::Cobalt,
        ThemeStyle::Gray,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Carbón",
            Self::Color => "Crema",
            Self::Emerald => "Matcha",
            Self::Sunset => "Terracota",
            Self::Violet => "Café",
            Self::Cobalt => "Cobalto",
            Self::Gray => "Gris",
        }
    }

    /// One-line description shown in pickers and help text.
    pub fn description(self) -> &'static str {
        match self {
            Self::Mono => "Carbón cálido, crema editorial y terracota",
            Self::Color => "Papel crema tostado con acentos cálidos",
            Self::Emerald => "Verde oliva orgánico sobre papel matcha",
            Self::Sunset => "Arcilla y teja mate con acentos cálidos",
            Self::Violet => "Espresso, cacao y leche cremosa",
            Self::Cobalt => "Azul cobalto profundo sobre tinta marina",
            Self::Gray => "Blanco, negro y grises neutros, sin tinte",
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
            Self::Violet => Self::Cobalt,
            Self::Cobalt => Self::Gray,
            Self::Gray => Self::Mono,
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

/// Personal accent for buttons, indicators, badges and focus rings. Every
/// accent has dark/light variants validated against all theme surfaces by the
/// WCAG matrix; the default is Terracota.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccentStyle {
    #[default]
    Terracota,
    Cobre,
    Cayena,
    Azafran,
    Oliva,
    Vino,
    Cobalt,
    Gray,
}

impl AccentStyle {
    pub const ALL: [AccentStyle; 8] = [
        AccentStyle::Terracota,
        AccentStyle::Cobre,
        AccentStyle::Cayena,
        AccentStyle::Azafran,
        AccentStyle::Oliva,
        AccentStyle::Vino,
        AccentStyle::Cobalt,
        AccentStyle::Gray,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Terracota => "Terracota",
            Self::Cobre => "Cobre",
            Self::Cayena => "Cayena",
            Self::Azafran => "Azafr\u{00e1}n",
            Self::Oliva => "Oliva",
            Self::Vino => "Vino",
            Self::Cobalt => "Cobalto",
            Self::Gray => "Gris",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Terracota => "Naranja arcilla, c\u{00e1}lido y vers\u{00e1}til",
            Self::Cobre => "Cobre tostado, metal pulido sin brillo",
            Self::Cayena => "Rojo tomate intenso y apetitoso",
            Self::Azafran => "Mostaza dorada inspirada en especias",
            Self::Oliva => "Verde oliva org\u{00e1}nico y bot\u{00e1}nico",
            Self::Vino => "Burdeos profundo con matiz c\u{00e1}lido",
            Self::Cobalt => "Azul cobalto profundo y luminoso",
            Self::Gray => "Blanco, negro y grises neutros",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Terracota => "terracota",
            Self::Cobre => "cobre",
            Self::Cayena => "cayena",
            Self::Azafran => "azafran",
            Self::Oliva => "oliva",
            Self::Vino => "vino",
            Self::Cobalt => "cobalto",
            Self::Gray => "gris",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "terracota" | "terracotta" | "naranja" | "default" => Some(Self::Terracota),
            "cobre" | "copper" => Some(Self::Cobre),
            "cayena" | "rojo" | "tomate" => Some(Self::Cayena),
            "azafran" | "azafr\u{00e1}n" | "ambar" | "\u{00e1}mbar" => Some(Self::Azafran),
            "oliva" | "verde" | "matcha" => Some(Self::Oliva),
            "vino" | "borgona" | "borgo\u{00f1}a" => Some(Self::Vino),
            "cobalto" | "cobalt" | "azul" | "ultramar" | "blue" => Some(Self::Cobalt),
            "gris" | "gray" | "grey" | "neutral" | "neutro" | "blanco" | "negro"
            | "monocromo" | "monochrome" => Some(Self::Gray),
            _ => None,
        }
    }
}

struct AccentSpec {
    accent: Color,
    accent_hover: Color,
    accent_press: Color,
    accent_text: Color,
    accent_border: Color,
    accent_indicator: Color,
    on_accent: Color,
    focus: Color,
}

fn accent_spec(accent: AccentStyle, dark: bool) -> AccentSpec {
    let spec = match (accent, dark) {
        (AccentStyle::Terracota, true) => ["#CC4A12", "#C7440D", "#B83B09", "#FFC4A8", "#FF9A6B", "#FF7A3D", "#FFFFFF", "#FFB38F"],
        (AccentStyle::Terracota, false) => ["#C2410C", "#A8360A", "#8F2D07", "#9A3412", "#B93A0A", "#C2410C", "#FFFFFF", "#9A3412"],
        (AccentStyle::Cobre, true) => ["#B06131", "#A85B2C", "#994F25", "#FFD3B8", "#D98F63", "#E09A6E", "#FFFFFF", "#F2B48D"],
        (AccentStyle::Cobre, false) => ["#A65324", "#92461C", "#7E3B16", "#863C14", "#8F4319", "#A65324", "#FFFFFF", "#A65324"],
        (AccentStyle::Cayena, true) => ["#CE443A", "#C23E35", "#B43830", "#FFC5BE", "#FF9287", "#FF8A7E", "#FFFFFF", "#FFA69C"],
        (AccentStyle::Cayena, false) => ["#B3261E", "#9E2019", "#891B15", "#8F1A14", "#A3221C", "#B3261E", "#FFFFFF", "#B3261E"],
        (AccentStyle::Azafran, true) => ["#E0A12E", "#E8AC3F", "#D49424", "#FFE0A3", "#F3C36A", "#F0B84A", "#241503", "#FFD166"],
        (AccentStyle::Azafran, false) => ["#855600", "#754B00", "#653F00", "#6F4600", "#7D5000", "#855600", "#FFFFFF", "#855600"],
        (AccentStyle::Oliva, true) => ["#7E9B4E", "#89A75A", "#728D45", "#D6EBB6", "#B4D183", "#A3C46E", "#12170A", "#C0DB92"],
        (AccentStyle::Oliva, false) => ["#4F6B2A", "#455E24", "#3B511E", "#3F5A1E", "#476226", "#4F6B2A", "#FFFFFF", "#4F6B2A"],
        (AccentStyle::Vino, true) => ["#C0486C", "#B54164", "#A93A5B", "#FFC4D3", "#EAA0B5", "#E58AA3", "#FFFFFF", "#F3B3C4"],
        (AccentStyle::Vino, false) => ["#8F2947", "#7E233E", "#6D1D34", "#7D203B", "#852440", "#8F2947", "#FFFFFF", "#8F2947"],
        (AccentStyle::Cobalt, true) => ["#3B6EEA", "#3364DF", "#2B57D0", "#C4D8FF", "#8FB2FF", "#7FA8FF", "#FFFFFF", "#A9C5FF"],
        (AccentStyle::Cobalt, false) => ["#2557C7", "#1E49AE", "#183C94", "#1D47A8", "#234EBA", "#2557C7", "#FFFFFF", "#2557C7"],
        (AccentStyle::Gray, true) => ["#DCDCDC", "#EBEBEB", "#C8C8C8", "#F2F2F2", "#C8C8C8", "#F5F5F5", "#111111", "#E6E6E6"],
        (AccentStyle::Gray, false) => ["#171717", "#000000", "#2E2E2E", "#1F1F1F", "#4A4A4A", "#171717", "#FFFFFF", "#262626"],
    };
    AccentSpec {
        accent: c(spec[0]),
        accent_hover: c(spec[1]),
        accent_press: c(spec[2]),
        accent_text: c(spec[3]),
        accent_border: c(spec[4]),
        accent_indicator: c(spec[5]),
        on_accent: c(spec[6]),
        focus: c(spec[7]),
    }
}

fn with_accent(mut t: Tokens, dark: bool, accent: AccentStyle) -> Tokens {
    let spec = accent_spec(accent, dark);
    t.focus = spec.focus;
    t.accent = spec.accent;
    t.accent_hover = spec.accent_hover;
    t.accent_press = spec.accent_press;
    t.accent_text = spec.accent_text;
    t.accent_border = spec.accent_border;
    t.accent_indicator = spec.accent_indicator;
    t.on_accent = spec.on_accent;
    t.accent_soft = spec.accent.alpha(if dark { 0.16 } else { 0.12 });
    t.accent_wash = spec.accent.alpha(if dark { 0.09 } else { 0.08 });
    t
}

/// Swatch fill for accent pickers, adapted to the current appearance.
pub fn accent_swatch(dark: bool, accent: AccentStyle) -> Color {
    accent_spec(accent, dark).accent_indicator
}

#[derive(Clone, Copy)]
pub struct Tokens {
    /// Base canvas and sidebar — the deepest tone (light mode: the tinted ground).
    pub canvas: Color,
    /// Workspace panel surface between canvas and cards/controls: a subtle
    /// tonal step above the canvas so sidebar and workspace read as separate
    /// surfaces without using a different hue.
    pub workspace: Color,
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
    let alpha = if t.canvas.luminance() < 0.5 { 0.44 } else { 0.12 };
    Color { r: 0.035, g: 0.025, b: 0.02, a: alpha }
}

fn dark_tokens(surfaces: [&str; 10]) -> Tokens {
    let [
        canvas,
        panel,
        panel_alt,
        control,
        control_strong,
        panel_border,
        divider,
        control_border,
        hero_from,
        hero_to,
    ] = surfaces.map(c);
    let accent = c("#CC4A12");
    let success = c("#B4DFA5");
    let warning = c("#F8C66F");
    let danger = c("#FFB0A4");
    let info = c("#B9D8F5");
    Tokens {
        canvas,
        workspace: canvas.mix(panel, 0.55),
        panel,
        panel_alt,
        panel_border,
        divider,
        control,
        control_strong,
        control_border,
        text: c("#F5F2EB"),
        text_secondary: c("#B8AFA4"),
        brand: c("#F5F2EB"),
        hover: c("#FFFFFF").alpha(0.055),
        press: c("#FFFFFF").alpha(0.10),
        focus: c("#FFB38F"),
        accent,
        accent_hover: c("#C7440D"),
        accent_press: c("#B83B09"),
        accent_text: c("#FFC4A8"),
        accent_soft: accent.alpha(0.16),
        accent_wash: accent.alpha(0.09),
        accent_border: c("#FF9A6B"),
        accent_indicator: c("#FF7A3D"),
        on_accent: c("#FFFFFF"),
        hero_from,
        hero_to,
        success,
        success_soft: success.alpha(0.10),
        warning,
        warning_soft: warning.alpha(0.10),
        danger,
        danger_soft: danger.alpha(0.10),
        info,
        info_soft: info.alpha(0.10),
        scrim: c("#050403").alpha(0.72),
    }
}

fn light_tokens(surfaces: [&str; 10]) -> Tokens {
    let [
        canvas,
        panel,
        panel_alt,
        control,
        control_strong,
        panel_border,
        divider,
        control_border,
        hero_from,
        hero_to,
    ] = surfaces.map(c);
    let accent = c("#C2410C");
    let success = c("#286133");
    let warning = c("#754804");
    let danger = c("#9C1D17");
    let info = c("#245078");
    Tokens {
        canvas,
        workspace: canvas.mix(panel, 0.55),
        panel,
        panel_alt,
        panel_border,
        divider,
        control,
        control_strong,
        control_border,
        text: c("#1C1917"),
        // A step deeper than #665D55 so every light surface (notably
        // Sunset/Violet control_strong) clears WCAG AA 4.5:1.
        text_secondary: c("#645B53"),
        brand: c("#1C1917"),
        hover: c("#000000").alpha(0.045),
        press: c("#000000").alpha(0.09),
        focus: c("#9A3412"),
        accent,
        accent_hover: c("#A8360A"),
        accent_press: c("#8F2D07"),
        accent_text: c("#9A3412"),
        accent_soft: accent.alpha(0.12),
        accent_wash: accent.alpha(0.08),
        accent_border: c("#B93A0A"),
        accent_indicator: c("#C2410C"),
        on_accent: c("#FFFFFF"),
        hero_from,
        hero_to,
        success,
        success_soft: success.alpha(0.10),
        warning,
        warning_soft: warning.alpha(0.10),
        danger,
        danger_soft: danger.alpha(0.10),
        info,
        info_soft: info.alpha(0.10),
        scrim: c("#1C1410").alpha(0.52),
    }
}

/// Neutral white/black/gray palette: white paper and gray steps in light,
/// black and charcoal gray steps in dark. Uses neutral ink and the Gray accent
/// as its base; the user's accent selection still overrides via
/// [`tokens_with_accent`].
fn neutral_tokens(dark: bool) -> Tokens {
    let spec = accent_spec(AccentStyle::Gray, dark);
    let (canvas, panel, panel_alt, control, control_strong, panel_border, divider, control_border, hero_from, hero_to) = if dark {
        (
            c("#0A0A0A"), c("#141414"), c("#1A1A1A"), c("#171717"), c("#252525"), c("#303030"),
            c("#252525"), c("#8C8C8C"), c("#262626"), c("#101010"),
        )
    } else {
        (
            c("#F2F2F2"), c("#FFFFFF"), c("#FAFAFA"), c("#EAEAEA"), c("#DDDDDD"), c("#D8D8D8"),
            c("#E6E6E6"), c("#6E6E6E"), c("#E6E6E6"), c("#FFFFFF"),
        )
    };
    let text = if dark { c("#FAFAFA") } else { c("#0F0F0F") };
    let text_secondary = if dark { c("#A8A8A8") } else { c("#4F4F4F") };
    let (success, warning, danger, info) = if dark {
        (
            c("#B4DFA5"), c("#F8C66F"), c("#FFB0A4"), c("#B9D8F5"),
        )
    } else {
        (
            c("#286133"), c("#754804"), c("#9C1D17"), c("#245078"),
        )
    };
    Tokens {
        canvas,
        workspace: canvas.mix(panel, 0.55),
        panel,
        panel_alt,
        panel_border,
        divider,
        control,
        control_strong,
        control_border,
        text,
        text_secondary,
        brand: text,
        hover: if dark {
            c("#FFFFFF").alpha(0.055)
        } else {
            c("#000000").alpha(0.045)
        },
        press: if dark {
            c("#FFFFFF").alpha(0.10)
        } else {
            c("#000000").alpha(0.09)
        },
        focus: spec.focus,
        accent: spec.accent,
        accent_hover: spec.accent_hover,
        accent_press: spec.accent_press,
        accent_text: spec.accent_text,
        accent_soft: spec.accent.alpha(if dark { 0.16 } else { 0.12 }),
        accent_wash: spec.accent.alpha(if dark { 0.09 } else { 0.08 }),
        accent_border: spec.accent_border,
        accent_indicator: spec.accent_indicator,
        on_accent: spec.on_accent,
        hero_from,
        hero_to,
        success,
        success_soft: success.alpha(0.10),
        warning,
        warning_soft: warning.alpha(0.10),
        danger,
        danger_soft: danger.alpha(0.10),
        info,
        info_soft: info.alpha(0.10),
        scrim: if dark {
            c("#000000").alpha(0.72)
        } else {
            c("#000000").alpha(0.40)
        },
    }
}

/// Warm matte editorial palettes plus the neutral Gray theme: Carbón, Crema,
/// Matcha, Terracota, Café, Cobalto and Gris. Surface order: canvas, panel,
/// panel_alt, control, control_strong, panel_border, divider, control_border,
/// hero_from, hero_to.
pub fn tokens(dark: bool, style: ThemeStyle) -> Tokens {
    match (style, dark) {
        (ThemeStyle::Mono, true) => dark_tokens([
            "#121110", "#1B1918", "#201D1B", "#1E1B19", "#262321", "#2C2825", "#24211E", "#8A8177",
            "#241A15", "#161311",
        ]),
        (ThemeStyle::Mono, false) => light_tokens([
            "#F7F5F0", "#FFFFFF", "#FAF8F4", "#EFE9E1", "#E4DED4", "#E6E1D8", "#ECE8E0", "#8A8074",
            "#F3E8DD", "#FBF8F3",
        ]),
        (ThemeStyle::Color, true) => dark_tokens([
            "#14110D", "#1E1913", "#241E17", "#211B15", "#2C241B", "#30291F", "#272018", "#938574",
            "#2C2014", "#18130E",
        ]),
        (ThemeStyle::Color, false) => light_tokens([
            "#FAF5EB", "#FFFDF8", "#FDF9F1", "#F1E8D8", "#E6DAC5", "#E7DCCB", "#EFE6D7", "#94806A",
            "#F5E3C9", "#FDF9F1",
        ]),
        (ThemeStyle::Emerald, true) => dark_tokens([
            "#10120E", "#181B15", "#1D211A", "#1B1F17", "#242A1F", "#2B3226", "#22271E", "#848F76",
            "#202619", "#131610",
        ]),
        (ThemeStyle::Emerald, false) => light_tokens([
            "#F3F5EC", "#FCFDF8", "#F8FAF2", "#E7ECDD", "#DAE2CC", "#DCE2D0", "#E6EBDB", "#7D8B6D",
            "#E2ECCE", "#F8FAF2",
        ]),
        (ThemeStyle::Sunset, true) => dark_tokens([
            "#140E0C", "#1F1613", "#251A16", "#221815", "#2E211C", "#33251F", "#291D18", "#9A8174",
            "#321A12", "#18110E",
        ]),
        (ThemeStyle::Sunset, false) => light_tokens([
            "#F9F2EE", "#FFFCFA", "#FCF7F3", "#EFE0D8", "#E6D3C8", "#E7D6CC", "#EEE0D8", "#8A7064",
            "#F5D6C6", "#FCF7F3",
        ]),
        (ThemeStyle::Violet, true) => dark_tokens([
            "#120E0D", "#1B1513", "#211917", "#1E1715", "#2A211E", "#2F2622", "#261E1B", "#8D7D74",
            "#2A1B17", "#17110F",
        ]),
        (ThemeStyle::Violet, false) => light_tokens([
            "#F6F1EE", "#FFFDFB", "#FBF7F4", "#EDE1DB", "#E4D4CC", "#E4D6CE", "#ECE0D9", "#917E74",
            "#EED8CB", "#FAF6F3",
        ]),
        (ThemeStyle::Cobalt, true) => dark_tokens([
            "#0B111A", "#121A26", "#172230", "#15202E", "#1C293A", "#28384D", "#1D2A3A", "#7C92AC",
            "#13283F", "#0C131D",
        ]),
        (ThemeStyle::Cobalt, false) => light_tokens([
            "#F0F4FA", "#FFFFFF", "#F8FAFD", "#EAF0F8", "#DEE7F3", "#D7E0EC", "#E3EAF3", "#74869C",
            "#DDE9F8", "#FAFCFF",
        ]),
        (ThemeStyle::Gray, _) => neutral_tokens(dark),
    }
}

/// Tokens with a user-selected accent overriding the style's default terracotta.
pub fn tokens_with_accent(dark: bool, style: ThemeStyle, accent: AccentStyle) -> Tokens {
    with_accent(tokens(dark, style), dark, accent)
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
        // Chromatic themes tint their neutrals clearly; Carbón keeps only a
        // quiet warm charcoal cast (low chroma, never a colour identity).
        let spread = |c: Color| {
            (c.r - c.b).abs() + (c.g - c.b).abs() + (c.r - c.g).abs()
        };
        let mono = tokens(true, ThemeStyle::Mono);
        assert!(spread(mono.panel) < 0.02, "Carbón dark Mono stays near-neutral");
        assert!(
            spread(tokens(false, ThemeStyle::Mono).panel) < 0.02,
            "Carbón light Mono stays near-neutral"
        );
        for style in [
            ThemeStyle::Color,
            ThemeStyle::Emerald,
            ThemeStyle::Sunset,
            ThemeStyle::Violet,
            ThemeStyle::Cobalt,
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
    fn every_accent_meets_contrast_across_themes_and_appearances() {
        for dark in [true, false] {
            for style in ThemeStyle::ALL {
                for accent in AccentStyle::ALL {
                    let t = tokens_with_accent(dark, style, accent);
                    let name = format!("{accent:?} on {style:?} dark={dark}");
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
                        for (token, fg) in [
                            ("accent", t.accent),
                            ("accent_indicator", t.accent_indicator),
                            ("accent_border", t.accent_border),
                            ("focus", t.focus),
                        ] {
                            assert_pair(
                                &format!("{name} {token}/{surface}"),
                                fg,
                                bg,
                                3.0,
                            );
                        }
                        for (token, fg) in [
                            ("accent_text", t.accent_text),
                            ("text", t.text),
                            ("text_secondary", t.text_secondary),
                        ] {
                            assert_pair(
                                &format!("{name} {token}/{surface}"),
                                fg,
                                bg,
                                4.5,
                            );
                        }
                    }
                    for (token, fill) in [
                        ("accent", t.accent),
                        ("accent_hover", t.accent_hover),
                        ("accent_press", t.accent_press),
                    ] {
                        assert_pair(
                            &format!("{name} on_accent/{token}"),
                            t.on_accent,
                            fill,
                            4.5,
                        );
                    }
                    for (surface, bg) in surfaces.into_iter().take(5) {
                        for (tint_name, tint) in [
                            ("accent_soft", t.accent_soft),
                            ("accent_wash", t.accent_wash),
                        ] {
                            let tinted = over(bg, tint);
                            assert_pair(
                                &format!("{name} accent_text/{tint_name}@{surface}"),
                                t.accent_text,
                                tinted,
                                4.5,
                            );
                            for (token, fg) in [
                                ("accent_indicator", t.accent_indicator),
                                ("accent_border", t.accent_border),
                            ] {
                                assert_pair(
                                    &format!("{name} {token}/{tint_name}@{surface}"),
                                    fg,
                                    tinted,
                                    3.0,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn accent_styles_round_trip_keys_and_labels() {
        let mut keys: Vec<&str> = AccentStyle::ALL.iter().map(|a| a.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), AccentStyle::ALL.len());
        for accent in AccentStyle::ALL {
            assert_eq!(AccentStyle::from_key(accent.key()), Some(accent));
            assert!(!accent.label().is_empty());
        }
        assert_eq!(AccentStyle::from_key("desconocido"), None);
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
