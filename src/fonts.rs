//! Interface font selection.
//!
//! Space Grotesk (SIL OFL 1.1) is the default face for the whole window: a warm
//! geometric sans that reads cozier and more finished than a terminal mono. The
//! user can switch to any bundled or installed system family from Ajustes; the
//! chosen family is persisted in `prefs.txt` and applied to both Rune family
//! slots so labels, controls, body copy and monospace fragments all follow it.

use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontOption {
    pub name: String,
    pub bundled: bool,
    pub monospace: bool,
    /// Available weights (100..=900) for the family, sorted ascending.
    pub weights: Vec<u16>,
}

/// Default UI typeface bundled with LUMON Desktop.
pub const DEFAULT_FONT_FAMILY: &str = "Space Grotesk";
/// Matches the persistence sanitizer cap for family names.
pub const FONT_FAMILY_MAX_CHARS: usize = 80;

/// Families shipped or embedded with the app, offered before system fonts.
/// Weights mirror the bundled files: Space Grotesk's variable TTF spans
/// 300-700, OpenMono has five static faces, and Inter has three inside Rune.
const BUNDLED_FAMILIES: &[(&str, bool, &[u16])] = &[
    ("Space Grotesk", false, &[300, 400, 500, 600, 700]),
    ("OpenMono", true, &[400, 500, 600, 700, 800]),
    ("Inter", false, &[400, 500, 600]),
];

/// Human label for a CSS/OpenType weight.
pub fn weight_label(weight: u16) -> String {
    match weight {
        100 => "Thin".to_string(),
        200 => "ExtraLight".to_string(),
        300 => "Light".to_string(),
        400 => "Regular".to_string(),
        500 => "Medium".to_string(),
        600 => "SemiBold".to_string(),
        700 => "Bold".to_string(),
        800 => "ExtraBold".to_string(),
        900 => "Black".to_string(),
        other => format!("Peso {other}"),
    }
}

/// CSS family list for one concrete family name. Rune accepts CSS family lists
/// in `AppSpec::families` and `Tx::set_font_families`; quoting keeps names with
/// spaces or punctuation intact.
pub fn css_family(name: &str) -> String {
    let name = name.trim();
    let name = if name.is_empty() { DEFAULT_FONT_FAMILY } else { name };
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Apply a family to both Rune text slots immediately (sans + mono).
pub fn apply(tx: &mut rune::Tx, name: &str) {
    let css = css_family(name);
    tx.set_font_families(css.clone(), css);
}

/// Bundled families first, then installed system families sorted and
/// deduplicated case-insensitively. Built once per process.
pub fn available_fonts() -> &'static [FontOption] {
    static OPTIONS: OnceLock<Vec<FontOption>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut options: Vec<FontOption> = BUNDLED_FAMILIES
            .iter()
            .map(|&(name, monospace, weights)| FontOption {
                name: name.to_string(),
                bundled: true,
                monospace,
                weights: weights.to_vec(),
            })
            .collect();
        let mut seen: HashSet<String> = options
            .iter()
            .map(|option| option.name.to_lowercase())
            .collect();
        for family in rune::text::installed_families() {
            let name = family.name().trim();
            if name.is_empty() {
                continue;
            }
            if seen.insert(name.to_lowercase()) {
                options.push(FontOption {
                    name: name.to_string(),
                    bundled: false,
                    monospace: family.monospace(),
                    weights: family.weights().to_vec(),
                });
            }
        }
        options
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_family_quotes_and_escapes_names() {
        assert_eq!(css_family("Space Grotesk"), "\"Space Grotesk\"");
        assert_eq!(css_family("OpenMono"), "\"OpenMono\"");
        assert_eq!(css_family("  Segoe UI  "), "\"Segoe UI\"");
        assert_eq!(css_family("A\"B"), "\"A\\\"B\"");
        assert_eq!(css_family("  "), "\"Space Grotesk\"");
    }

    #[test]
    fn available_fonts_include_bundled_default_first_and_unique_names() {
        let fonts = available_fonts();
        assert_eq!(fonts[0].name, DEFAULT_FONT_FAMILY);
        assert!(fonts[0].bundled);
        assert_eq!(fonts[0].weights, vec![300, 400, 500, 600, 700]);
        assert!(fonts.iter().any(|font| font.name == "Inter"));
        assert!(fonts.iter().any(|font| font.name == "OpenMono"));
        let unique: HashSet<String> = fonts.iter().map(|f| f.name.to_lowercase()).collect();
        assert_eq!(unique.len(), fonts.len());
        assert_eq!(weight_label(400), "Regular");
        assert_eq!(weight_label(600), "SemiBold");
        assert_eq!(weight_label(800), "ExtraBold");
    }
}
