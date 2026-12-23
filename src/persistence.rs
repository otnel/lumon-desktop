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
use crate::agency;
use crate::catalog;
use crate::location;
use crate::merchant;
use crate::theme::{Appearance, ThemeStyle};

fn hex_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 2);
    for byte in value.as_bytes() {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn hex_decode(value: &str) -> Option<String> {
    if !value.len().is_multiple_of(2) {
        return None;
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    let raw = value.as_bytes();
    for pair in raw.as_chunks::<2>().0 {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        bytes.push(((hi << 4) | lo) as u8);
    }
    String::from_utf8(bytes).ok()
}

fn safe_text(value: &str, max_chars: usize) -> String {
    let cleaned: String = value
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect();
    cleaned.trim().to_string()
}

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
    for business in &s.merchant.local_businesses {
        out.push_str(&format!(
            "merchant_business={}|{}|{}|{}|{}|{}|{}\n",
            business.id,
            hex_encode(&business.owner_email),
            hex_encode(&business.name),
            hex_encode(&business.category),
            hex_encode(&business.address),
            business.zone_idx,
            business.prep_minutes
        ));
    }
    for product in &s.merchant.products {
        out.push_str(&format!(
            "merchant_product={}|{}|{}|{}|{}|{}|{}\n",
            product.id,
            product.business_idx,
            hex_encode(&product.name),
            hex_encode(&product.description),
            hex_encode(&product.category),
            product.price.max(1),
            if product.available { 1 } else { 0 }
        ));
    }
    out.push_str(&format!("negocio_business={}\n", s.negocio_business));
    out.push_str(&format!("favorites={favorites}\n"));
    out.push_str(&format!("onboarding_seen={seen}\n"));
    if !seen {
        out.push_str("first_run=1\n");
    }
    if let Some(owner) = &s.agency.owner {
        out.push_str(&format!("agency_owner={}\n", hex_encode(owner)));
    }
    if s.agency.name != "Mi agencia" || s.agency.sample {
        out.push_str(&format!("agency_name={}\n", hex_encode(&s.agency.name)));
    }
    if s.agency.sample {
        out.push_str("agency_sample=1\n");
    }
    for courier in &s.agency.couriers {
        out.push_str(&format!(
            "agency_courier={}|{}|{}|{}|{}|{}|{}|{}|{:.6}|{:.6}\n",
            courier.id,
            hex_encode(&courier.name),
            courier.zone_idx,
            courier.presence.code(),
            courier.offers_accepted,
            courier.offers_denied,
            courier.offers_pending,
            courier.deliveries_completed,
            courier.lat,
            courier.lng
        ));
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
            "merchant_business" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 7 && state.merchant.local_businesses.len() < 32 {
                    let id = parts[0].parse::<u32>().ok();
                    let owner = hex_decode(parts[1]).map(|v| safe_text(&v, 120));
                    let name = hex_decode(parts[2]).map(|v| safe_text(&v, 60));
                    let category = hex_decode(parts[3]).map(|v| safe_text(&v, 40));
                    let address = hex_decode(parts[4]).map(|v| safe_text(&v, 100));
                    let zone_idx = parts[5].parse::<usize>().ok();
                    let prep_minutes = parts[6].parse::<u32>().ok();
                    if let (Some(id), Some(owner), Some(name), Some(category), Some(address), Some(zone_idx), Some(prep_minutes)) = (
                        id,
                        owner,
                        name,
                        category,
                        address,
                        zone_idx,
                        prep_minutes,
                    ) {
                        let valid = !name.is_empty()
                            && !owner.is_empty()
                            && zone_idx < location::ZONES.len()
                            && state
                                .merchant
                                .local_businesses
                                .iter()
                                .all(|b| b.id != id);
                        if valid {
                            let category = if category.is_empty() {
                                "Comercios locales".to_string()
                            } else {
                                category
                            };
                            state.merchant.local_businesses.push(merchant::LocalBusiness {
                                id,
                                owner_email: owner.to_ascii_lowercase(),
                                name,
                                category,
                                address,
                                zone_idx,
                                prep_minutes: prep_minutes.clamp(5, 180),
                            });
                            state.merchant.next_business_id = state
                                .merchant
                                .next_business_id
                                .max(id.saturating_add(1));
                        }
                    }
                }
            }
            "negocio_business" => {
                if let Ok(v) = value.parse::<usize>() {
                    let max = catalog::SNAPSHOT_BUSINESSES
                        .len()
                        .saturating_add(state.merchant.local_businesses.len())
                        .saturating_sub(1);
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
                    if idx >= catalog::SNAPSHOT_PRODUCTS.len() + state.merchant.products.len() {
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
            "merchant_product" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 7 && state.merchant.products.len() < 256 {
                    let id = parts[0].parse::<u32>().ok();
                    let business_idx = parts[1].parse::<usize>().ok();
                    let name = hex_decode(parts[2]).map(|v| safe_text(&v, 80));
                    let description = hex_decode(parts[3]).map(|v| safe_text(&v, 400));
                    let category = hex_decode(parts[4]).map(|v| safe_text(&v, 60));
                    let price = parts[5].parse::<i64>().ok();
                    let available = parse_bool(parts[6]);
                    if let (Some(id), Some(business_idx), Some(name), Some(description), Some(category), Some(price), Some(available)) = (
                        id,
                        business_idx,
                        name,
                        description,
                        category,
                        price,
                        available,
                    ) {
                        let max_business = catalog::SNAPSHOT_BUSINESSES
                            .len()
                            .saturating_add(state.merchant.local_businesses.len());
                        let valid = !name.is_empty()
                            && price > 0
                            && business_idx < max_business
                            && state.merchant.products.iter().all(|p| p.id != id);
                        if valid {
                            let category = if category.is_empty() {
                                "Varios".to_string()
                            } else {
                                category
                            };
                            state.merchant.products.push(merchant::MerchantProduct {
                                id,
                                business_idx,
                                name,
                                description,
                                category,
                                price,
                                available,
                            });
                            state.merchant.next_id = state
                                .merchant
                                .next_id
                                .max(id.saturating_add(1));
                        }
                    }
                }
            }
            "agency_owner" => {
                if let Some(owner) = hex_decode(value) {
                    let owner = safe_text(&owner, 120).to_ascii_lowercase();
                    if !owner.is_empty() {
                        state.agency.owner = Some(owner);
                    }
                }
            }
            "agency_name" => {
                if let Some(name) = hex_decode(value) {
                    let name = safe_text(&name, 80);
                    if !name.is_empty() {
                        state.agency.name = name;
                    }
                }
            }
            "agency_sample" => {
                if let Some(sample) = parse_bool(&lower) {
                    state.agency.sample = sample;
                }
            }
            "agency_courier" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 10 && state.agency.couriers.len() < 64 {
                    let id = parts[0].parse::<u32>().ok();
                    let name = hex_decode(parts[1]).map(|v| safe_text(&v, 60));
                    let zone_idx = parts[2].parse::<usize>().ok();
                    let presence = agency::Presence::from_code(parts[3]);
                    let accepted = parts[4].parse::<u32>().ok();
                    let denied = parts[5].parse::<u32>().ok();
                    let pending = parts[6].parse::<u32>().ok();
                    let deliveries = parts[7].parse::<u32>().ok();
                    let lat = parts[8].parse::<f32>().ok();
                    let lng = parts[9].parse::<f32>().ok();
                    if let (
                        Some(id),
                        Some(name),
                        Some(zone_idx),
                        Some(presence),
                        Some(accepted),
                        Some(denied),
                        Some(pending),
                        Some(deliveries),
                        Some(lat),
                        Some(lng),
                    ) = (
                        id,
                        name,
                        zone_idx,
                        presence,
                        accepted,
                        denied,
                        pending,
                        deliveries,
                        lat,
                        lng,
                    ) {
                        let valid = !name.is_empty()
                            && zone_idx < location::ZONES.len()
                            && state.agency.couriers.iter().all(|c| c.id != id);
                        if valid {
                            let zone = &location::ZONES[zone_idx];
                            let lat = if lat.is_finite() { lat } else { zone.lat };
                            let lng = if lng.is_finite() { lng } else { zone.lng };
                            state.agency.couriers.push(agency::Courier {
                                id,
                                name,
                                zone_idx,
                                presence,
                                lat,
                                lng,
                                last_fix: None,
                                offers_accepted: accepted.min(1_000_000),
                                offers_denied: denied.min(1_000_000),
                                offers_pending: pending.min(1_000_000),
                                deliveries_completed: deliveries.min(1_000_000),
                            });
                            state.agency.next_id = state
                                .agency
                                .next_id
                                .max(id.saturating_add(1));
                        }
                    }
                }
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
    if state.agency.selected.is_none() {
        state.agency.selected = state.agency.couriers.first().map(|c| c.id);
    }
    merchant::sync_catalog(state);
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
        assert_eq!(state.negocio_business, catalog::businesses().len() - 1);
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
    fn merchant_catalog_and_agency_roster_round_trip() {
        let mut state = State::default();
        state.merchant.products.push(merchant::MerchantProduct {
            id: 3,
            business_idx: 2,
            name: "Casado \"especial\"\n".to_string(),
            description: "Con plátano maduro".to_string(),
            category: "Casados".to_string(),
            price: 4200,
            available: false,
        });
        state.merchant.next_id = 4;
        state.merchant.local_businesses.push(merchant::LocalBusiness {
            id: 7,
            owner_email: "duena@lumon.cr".to_string(),
            name: "Panadería La Marina".to_string(),
            category: "Panadería".to_string(),
            address: "Avenida 2".to_string(),
            zone_idx: 1,
            prep_minutes: 30,
        });
        state.merchant.next_business_id = 8;
        state.role = crate::Role::CourierAdmin;
        agency::load_sample(&mut state);
        state.agency.name = "Agencia Limón".to_string();
        state.agency.owner = Some("courier@lumon.cr".to_string());

        let encoded = encode(&state);
        let mut loaded = State::default();
        apply_text(&mut loaded, &encoded);

        assert_eq!(loaded.merchant.products.len(), 1);
        let product = &loaded.merchant.products[0];
        assert_eq!(product.id, 3);
        assert_eq!(product.business_idx, 2);
        assert_eq!(product.name, "Casado \"especial\"");
        assert_eq!(product.price, 4200);
        assert!(!product.available);
        assert_eq!(loaded.merchant.next_id, 4);

        assert_eq!(loaded.merchant.local_businesses.len(), 1);
        let business = &loaded.merchant.local_businesses[0];
        assert_eq!(business.id, 7);
        assert_eq!(business.owner_email, "duena@lumon.cr");
        assert_eq!(business.name, "Panadería La Marina");
        assert_eq!(business.zone_idx, 1);
        assert_eq!(loaded.merchant.next_business_id, 8);
        assert_eq!(catalog::businesses().len(), catalog::SNAPSHOT_BUSINESSES.len() + 1);

        assert_eq!(loaded.agency.owner.as_deref(), Some("courier@lumon.cr"));
        assert_eq!(loaded.agency.name, "Agencia Limón");
        assert!(loaded.agency.sample);
        assert_eq!(loaded.agency.couriers.len(), 4);
        assert_eq!(loaded.agency.couriers[0].name, "Ana Rojas");
        assert_eq!(loaded.agency.couriers[0].offers_accepted, 18);
        assert_eq!(loaded.agency.couriers[2].presence, agency::Presence::Offline);
        assert_eq!(loaded.agency.selected, Some(1));
        assert_eq!(loaded.agency.next_id, 5);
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
