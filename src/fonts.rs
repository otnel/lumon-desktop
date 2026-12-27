//! Interface font selection.
//!
//! OpenMono (SIL OFL 1.1) is the default face for the whole window. The user can
//! switch to any bundled or installed system family from Ajustes; the chosen
//! family is persisted in `prefs.txt` and applied to both Rune family slots so
//! labels, controls, body copy and monospace fragments all follow it.

use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontOption {
    pub name: String,
    pub bundled: bool,
    pub monospace: bool,
}

/// Default UI typeface bundled with LUMON Desktop.
pub const DEFAULT_FONT_FAMILY: &str = "OpenMono";
/// Matches the persistence sanitizer cap for family names.
pub const FONT_FAMILY_MAX_CHARS: usize = 80;

/// Families shipped or embedded with the app, offered before system fonts.
const BUNDLED_FAMILIES: &[(&str, bool)] = &[
    ("OpenMono", true),
    ("Inter", false),
    ("Space Grotesk", false),
];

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
            .map(|&(name, monospace)| FontOption {
                name: name.to_string(),
                bundled: true,
                monospace,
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
        assert_eq!(css_family("OpenMono"), "\"OpenMono\"");
        assert_eq!(css_family("  Segoe UI  "), "\"Segoe UI\"");
        assert_eq!(css_family("A\"B"), "\"A\\\"B\"");
        assert_eq!(css_family("  "), "\"OpenMono\"");
    }

    #[test]
    fn available_fonts_include_bundled_default_first_and_unique_names() {
        let fonts = available_fonts();
        assert_eq!(fonts[0].name, DEFAULT_FONT_FAMILY);
        assert!(fonts[0].bundled);
        assert!(fonts.iter().any(|font| font.name == "Inter"));
        let unique: HashSet<String> = fonts.iter().map(|f| f.name.to_lowercase()).collect();
        assert_eq!(unique.len(), fonts.len());
    }
}
