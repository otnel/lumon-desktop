//! Local personalization persistence.
//!
//! Theme, appearance, zone, sort, Negocio business, favorites and onboarding
//! state are saved to a small `key=value` file under the user's config
//! directory. No external crates; every IO error is ignored so a read-only or
//! missing config directory never blocks the UI.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crate::State;
use crate::catalog;
use crate::location;
use crate::theme::{Appearance, ThemeStyle};

/// Last text written by [`autosave`] (or primed after [`load_into`]), so the
/// poll loop does not rewrite the file when nothing changed.
static LAST: Mutex<Option<String>> = Mutex::new(None);

fn last() -> MutexGuard<'static, Option<String>> {
    LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `%APPDATA%\lumon-desktop\prefs.txt` on Windows, otherwise
/// `$XDG_CONFIG_HOME/lumon-desktop/prefs.txt` or
/// `$HOME/.config/lumon-desktop/prefs.txt`.
fn prefs_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return Some(
                PathBuf::from(appdata)
                    .join("lumon-desktop")
                    .join("prefs.txt"),
            );
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("lumon-desktop").join("prefs.txt"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("lumon-desktop")
                .join("prefs.txt"),
        );
    }
    None
}

fn write_prefs(text: &str) -> bool {
    let Some(path) = prefs_path() else {
        return false;
    };
    let Some(dir) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    fs::write(&path, text.as_bytes()).is_ok()
}

/// Serialize the persisted fields as `key=value` lines.
pub fn encode(s: &State) -> String {
    let style = match s.theme_style {
        ThemeStyle::Mono => "mono",
        ThemeStyle::Color => "color",
    };
    let appearance = match s.appearance {
        Appearance::System => "system",
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let seen = !s.onboarding;
    let favorites = s
        .favorites
        .iter()
        .map(|idx| idx.to_string())
        .collect::<Vec<_>>()
        .join(",");

    let mut out = String::new();
    out.push_str(&format!("theme_style={style}\n"));
    out.push_str(&format!("appearance={appearance}\n"));
    out.push_str(&format!(
        "motion={}\n",
        if s.reduce_motion { "reduced" } else { "system" }
    ));
    out.push_str(&format!("zone={}\n", s.zone));
    out.push_str(&format!("sort={}\n", s.sort));
    out.push_str(&format!("negocio_business={}\n", s.negocio_business));
    out.push_str(&format!("favorites={favorites}\n"));
    out.push_str(&format!("onboarding_seen={seen}\n"));
    if !seen {
        out.push_str("first_run=1\n");
    }
    out
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn apply_text(state: &mut State, text: &str) {
    let mut onboarding_seen: Option<bool> = None;
    let mut first_run = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        let lower = value.to_ascii_lowercase();

        match key {
            "theme_style" => match lower.as_str() {
                "mono" | "monocromo" => state.theme_style = ThemeStyle::Mono,
                "color" => state.theme_style = ThemeStyle::Color,
                _ => {}
            },
            "appearance" => match lower.as_str() {
                "system" | "sistema" => state.appearance = Appearance::System,
                "light" | "claro" => state.appearance = Appearance::Light,
                "dark" | "oscuro" => state.appearance = Appearance::Dark,
                _ => {}
            },
            "motion" => match lower.as_str() {
                "reduced" | "reducido" | "reduce" => state.reduce_motion = true,
                "system" | "sistema" => state.reduce_motion = false,
                _ => {}
            },
            "zone" => {
                if let Ok(v) = value.parse::<usize>() {
                    let max = location::ZONES.len().saturating_sub(1);
                    state.zone = v.min(max);
                }
            }
            "sort" => {
                if let Ok(v) = value.parse::<usize>() {
                    state.sort = v.min(2);
                }
            }
            "negocio_business" => {
                if let Ok(v) = value.parse::<usize>() {
                    let max = catalog::BUSINESSES.len().saturating_sub(1);
                    state.negocio_business = v.min(max);
                }
            }
            "favorites" => {
                let mut favorites: Vec<usize> = Vec::new();
                for token in value.split(',') {
                    let token = token.trim();
                    if token.is_empty() {
                        continue;
                    }
                    let Ok(idx) = token.parse::<usize>() else {
                        continue;
                    };
                    if idx >= catalog::PRODUCTS.len() {
                        continue;
                    }
                    if favorites.len() >= 64 {
                        break;
                    }
                    if !favorites.contains(&idx) {
                        favorites.push(idx);
                    }
                }
                state.favorites = favorites;
            }
            "onboarding_seen" => onboarding_seen = parse_bool(&lower),
            "first_run" => first_run = parse_bool(&lower) == Some(true),
            _ => {}
        }
    }

    // Only reopen onboarding when the file explicitly records an unfinished
    // first run; a bare `onboarding_seen=false` (e.g. hand-written in tests)
    // leaves the flag untouched.
    if onboarding_seen == Some(false) && first_run {
        state.onboarding = true;
    }
}

/// Remember the current state as the last-saved text so the next [`autosave`]
/// with an unchanged state does not touch the file.
pub fn prime(state: &State) {
    *last() = Some(encode(state));
}

/// Read the prefs file (if present), apply valid values to `state`, then prime
/// the autosave cache so no immediate write happens.
pub fn load_into(state: &mut State) {
    if let Some(path) = prefs_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            apply_text(state, &text);
        }
    }
    prime(state);
}

/// Write the prefs file when the encoded state differs from the last saved
/// text. Returns `true` only when the file was actually written.
pub fn autosave(state: &State) -> bool {
    let text = encode(state);
    let mut guard = last();
    if guard.as_deref() == Some(text.as_str()) {
        return false;
    }
    let wrote = write_prefs(&text);
    // Remember the attempt even on failure so a poll loop does not hammer the
    // disk; a later state change will retry.
    *guard = Some(text);
    wrote
}

/// Remove the prefs file and forget the autosave cache. Returns `true` only
/// when a file was removed.
pub fn clear() -> bool {
    *last() = None;
    let Some(path) = prefs_path() else {
        return false;
    };
    fs::remove_file(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_round_trips_through_apply() {
        let mut state = State::default();
        state.theme_style = ThemeStyle::Color;
        state.appearance = Appearance::Dark;
        state.zone = 2;
        state.sort = 2;
        state.negocio_business = 1;
        state.favorites = vec![3, 7, 42];

        let encoded = encode(&state);
        let mut loaded = State::default();
        apply_text(&mut loaded, &encoded);

        assert_eq!(loaded.theme_style, ThemeStyle::Color);
        assert_eq!(loaded.appearance, Appearance::Dark);
        assert_eq!(loaded.zone, 2);
        assert_eq!(loaded.sort, 2);
        assert_eq!(loaded.negocio_business, 1);
        assert_eq!(loaded.favorites, vec![3, 7, 42]);
        assert!(!loaded.onboarding);
    }

    #[test]
    fn apply_clamps_filters_and_ignores_invalid_values() {
        let text = "theme_style=neon\nappearance=dark\nzone=99\nsort=9\n\
                    negocio_business=99\nfavorites=3,3,999999,-1,x,7\n\
                    onboarding_seen=false\n";
        let mut state = State::default();
        apply_text(&mut state, text);

        assert_eq!(state.theme_style, ThemeStyle::Mono, "invalid style ignored");
        assert_eq!(state.appearance, Appearance::Dark);
        assert_eq!(state.zone, location::ZONES.len() - 1);
        assert_eq!(state.sort, 2);
        assert_eq!(state.negocio_business, catalog::BUSINESSES.len() - 1);
        assert_eq!(state.favorites, vec![3, 7]);
        assert!(!state.onboarding, "no first_run key means no auto-open");
    }

    #[test]
    fn first_run_opens_onboarding_only_when_seen_false() {
        let mut state = State::default();
        apply_text(&mut state, "onboarding_seen=false\nfirst_run=1\n");
        assert!(state.onboarding);

        let mut seen = State::default();
        apply_text(&mut seen, "onboarding_seen=true\nfirst_run=1\n");
        assert!(!seen.onboarding);

        let mut legacy = State::default();
        apply_text(&mut legacy, "onboarding_seen=false\n");
        assert!(!legacy.onboarding);
    }

    #[test]
    fn motion_preference_round_trips_through_apply() {
        let mut state = State::default();
        state.reduce_motion = true;
        let encoded = encode(&state);
        assert!(encoded.contains("motion=reduced"));

        let mut restored = State::default();
        apply_text(&mut restored, &encoded);
        assert!(restored.reduce_motion);

        let mut system = State {
            reduce_motion: true,
            ..State::default()
        };
        apply_text(&mut system, "motion=system
");
        assert!(!system.reduce_motion);

        let mut bogus = State::default();
        apply_text(&mut bogus, "motion=warp
");
        assert!(!bogus.reduce_motion, "invalid value ignored");
    }

    #[test]
    fn onboarding_first_run_is_encoded_only_while_pending() {
        let mut state = State::default();
        state.onboarding = true;
        let pending = encode(&state);
        assert!(pending.contains("onboarding_seen=false"));
        assert!(pending.contains("first_run=1"));

        state.onboarding = false;
        let done = encode(&state);
        assert!(done.contains("onboarding_seen=true"));
        assert!(!done.contains("first_run=1"));
    }
}
