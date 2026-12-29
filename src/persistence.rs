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
use crate::agency_ops;
use crate::catalog;
use crate::location;
use crate::map_tiles;
use crate::merchant;
use crate::theme::{AccentStyle, Appearance, ThemeStyle};

/// How the app should choose its renderer at startup.
///
/// `Auto` lets Rune use a hardware GPU when one exists and stay on the software
/// CPU painter on GPU-less machines; `CpuOnly` forces the CPU painter until the
/// user switches back, and takes effect on the next launch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RendererMode {
    #[default]
    Auto,
    CpuOnly,
}

impl RendererMode {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::CpuOnly => "cpu",
        }
    }
}

fn parse_renderer_mode(value: &str) -> Option<RendererMode> {
    match value.trim().to_ascii_lowercase().as_str() {
        "auto" | "automatic" | "automatico" | "automático" => Some(RendererMode::Auto),
        "cpu" | "cpu_only" | "cpu-only" | "only" | "solo_cpu" | "solo-cpu" => {
            Some(RendererMode::CpuOnly)
        }
        _ => None,
    }
}

fn renderer_mode_in(text: &str) -> RendererMode {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("renderer="))
        .find_map(parse_renderer_mode)
        .unwrap_or_default()
}

/// Renderer preference read before the Rune app is built. Missing or invalid
/// prefs fall back to `Auto`; `RUNE_CPU_FIRST` remains Rune's runtime override.
pub fn startup_renderer_mode() -> RendererMode {
    prefs_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|text| renderer_mode_in(&text))
        .unwrap_or_default()
}

fn decode_font_family(value: &str) -> Option<String> {
    let value = value.trim();
    let decoded = hex_decode(value).unwrap_or_else(|| value.to_string());
    let clean = safe_text(&decoded, crate::fonts::FONT_FAMILY_MAX_CHARS);
    (!clean.is_empty()).then_some(clean)
}

fn font_family_in(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("font_family="))
        .find_map(decode_font_family)
}

/// Interface font family read before the Rune app is built so the first frame
/// uses the saved face. Missing or empty prefs fall back to OpenMono.
pub fn startup_font_family() -> String {
    prefs_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| font_family_in(&text))
        .unwrap_or_else(|| crate::fonts::DEFAULT_FONT_FAMILY.to_string())
}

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

fn push_capped<T>(items: &mut Vec<T>, item: T, cap: usize) {
    items.push(item);
    while items.len() > cap {
        items.remove(0);
    }
}

fn parse_optional_ts(raw: &str) -> Option<Option<u64>> {
    let value = raw.parse::<u64>().ok()?;
    Some(if value == 0 { None } else { Some(value) })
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
        ThemeStyle::Emerald => "emerald",
        ThemeStyle::Sunset => "sunset",
        ThemeStyle::Violet => "violet",
        ThemeStyle::Cobalt => "cobalt",
        ThemeStyle::Gray => "gray",
    };
    let appearance = match s.appearance {
        Appearance::System => "system",
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let seen = !s.onboarding;
    let mut favorite_tokens: Vec<String> = Vec::new();
    for id in &s.favorite_ids {
        if id.is_empty() {
            continue;
        }
        let token = format!("product:{id}");
        if !favorite_tokens.contains(&token) {
            favorite_tokens.push(token);
        }
    }
    for &idx in &s.favorites {
        let token = match idx.checked_sub(catalog::product_base()) {
            None => catalog::remote_product(idx)
                .map(|(id, _)| format!("product:{id}"))
                .or_else(|| Some(idx.to_string())),
            Some(i) => s.local_product_ids.get(i).map(|id| format!("local:{id}")),
        };
        if let Some(token) = token
            && !favorite_tokens.contains(&token)
        {
            favorite_tokens.push(token);
        }
    }
    let favorites = favorite_tokens.join(",");

    let mut out = String::new();
    out.push_str(&format!("theme_style={style}\n"));
    out.push_str(&format!("appearance={appearance}\n"));
    out.push_str(&format!("accent={}\n", s.accent.key()));
    out.push_str(&format!(
        "motion={}\n",
        if s.reduce_motion { "reduced" } else { "system" }
    ));
    let flag = |v: bool| if v { "true" } else { "false" };
    out.push_str(&format!("experimental_aurora={}\n", flag(s.experimental_aurora)));
    out.push_str(&format!("experimental_glass={}\n", flag(s.experimental_glass)));
    out.push_str(&format!("experimental_metal={}\n", flag(s.experimental_metal)));
    out.push_str(&format!("experimental_wow={}\n", flag(s.experimental_wow)));
    out.push_str(&format!("developer_hud={}\n", flag(s.developer_hud)));
    out.push_str(&format!("renderer={}\n", s.renderer_mode.key()));
    out.push_str(&format!("font_family={}\n", hex_encode(&s.font_family)));
    out.push_str(&format!("map_layer={}\n", s.map_layer.key()));
    out.push_str(&format!("map_detail={}\n", s.map_detail.key()));
    out.push_str(&format!(
        "map_auto_fit={}\n",
        if s.map_auto_fit { "true" } else { "false" }
    ));
    out.push_str(&format!("map_sync={}\n", s.map_sync_secs));
    if let Some(location) = &s.user_location {
        out.push_str(&format!(
            "location={}|{:.6}|{:.6}\n",
            hex_encode(&location.label),
            location.lat,
            location.lng
        ));
    }
    out.push_str(&format!("sort={}\n", s.sort));
    out.push_str(&format!("catalog_biz_base={}\n", catalog::business_base()));
    for business in &s.merchant.local_businesses {
        out.push_str(&format!(
            "merchant_business={}|{}|{}|{}|{}|{}|{}|{}|{:.6}|{:.6}|{}\n",
            business.id,
            hex_encode(&business.owner_email),
            hex_encode(&business.name),
            hex_encode(&business.category),
            hex_encode(&business.address),
            0,
            business.prep_minutes,
            if business.paused { 1 } else { 0 },
            business.lat,
            business.lng,
            hex_encode(&business.image_url)
        ));
    }
    for promo in &s.merchant.promotions {
        out.push_str(&format!(
            "merchant_promo={}|{}|{}|{}|{}|{}|{}\n",
            promo.id,
            promo.business_idx,
            hex_encode(&promo.code),
            promo.kind.code(),
            promo.value,
            promo.min_order,
            if promo.active { 1 } else { 0 }
        ));
    }
    for hours in &s.merchant.hours {
        out.push_str(&format!(
            "merchant_hours={}|{}|{}|{}|{}\n",
            hours.business_idx,
            hours.day,
            if hours.open { 1 } else { 0 },
            hex_encode(&hours.from),
            hex_encode(&hours.to)
        ));
    }
    for member in &s.merchant.team {
        out.push_str(&format!(
            "merchant_team={}|{}|{}|{}|{}\n",
            member.id,
            member.business_idx,
            hex_encode(&member.name),
            member.role.code(),
            if member.active { 1 } else { 0 }
        ));
    }
    for (number, stage) in &s.merchant.order_stages {
        out.push_str(&format!(
            "merchant_order_stage={}|{}\n",
            hex_encode(number),
            stage
        ));
    }
    for product in &s.merchant.products {
        out.push_str(&format!(
            "merchant_product={}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            product.id,
            product.business_idx,
            hex_encode(&product.name),
            hex_encode(&product.description),
            hex_encode(&product.category),
            product.price.max(1),
            if product.available { 1 } else { 0 },
            hex_encode(&product.sku),
            if product.track_stock { 1 } else { 0 },
            product.stock,
            if product.featured { 1 } else { 0 },
            hex_encode(&product.image_url)
        ));
    }
    for cat in &s.merchant.categories {
        out.push_str(&format!(
            "merchant_category={}|{}|{}\n",
            cat.id,
            cat.business_idx,
            hex_encode(&cat.name)
        ));
    }
    out.push_str(&format!("favorites={favorites}\n"));
    out.push_str(&format!("onboarding_seen={seen}\n"));
    out.push_str(&format!("auto_update={}\n", s.updater.auto_check));
    if !seen {
        out.push_str("first_run=1\n");
    }
    if let Some(owner) = &s.agency.owner {
        out.push_str(&format!("agency_owner={}\n", hex_encode(owner)));
    }
    if s.agency.name != "Mi agencia" {
        out.push_str(&format!("agency_name={}\n", hex_encode(&s.agency.name)));
    }
    for invite in &s.agency.invites {
        out.push_str(&format!(
            "agency_invite={}|{}|{}|{}|{}\n",
            invite.id,
            hex_encode(&invite.label),
            invite.created_at,
            invite.expires_at,
            invite.revoked_at.unwrap_or(0)
        ));
    }
    out.push_str(&format!("agency_invite_seq={}\n", s.agency.next_invite_id));
    for incident in &s.agency.incidents {
        out.push_str(&format!(
            "agency_incident={}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            incident.id,
            incident.courier_id,
            incident.severity.code(),
            incident.category.code(),
            hex_encode(&incident.description),
            incident.status.code(),
            incident.created_at,
            incident.resolved_at.unwrap_or(0),
            hex_encode(&incident.resolution)
        ));
    }
    out.push_str(&format!(
        "agency_incident_seq={}\n",
        s.agency.next_incident_id
    ));
    for event in &s.agency.audit {
        out.push_str(&format!(
            "agency_audit={}|{}|{}|{}|{}|{}|{}\n",
            event.id,
            event.at,
            hex_encode(&event.actor),
            event.role.code(),
            event.action.code(),
            hex_encode(&event.target),
            hex_encode(&event.reason)
        ));
    }
    out.push_str(&format!("agency_audit_seq={}\n", s.agency.next_audit_id));
    out.push_str(&format!(
        "agency_retention={}|{}|{}|{}\n",
        s.agency.retention.audit_days,
        s.agency.retention.incident_days,
        s.agency.retention.last_applied_at.unwrap_or(0),
        s.agency.retention.last_removed
    ));
    let scope = s.agency.retention_scope;
    out.push_str(&format!(
        "agency_retention_scope={}|{}|{}|{}|{}|{}\n",
        u8::from(scope.locations),
        u8::from(scope.sessions),
        u8::from(scope.invites),
        u8::from(scope.events),
        u8::from(scope.audit),
        u8::from(scope.incidents)
    ));
    if let Some(last_check) = s.agency.diagnostics_last {
        out.push_str(&format!("agency_diagnostics={last_check}\n"));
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

pub(crate) fn apply_text(state: &mut State, text: &str) {
    let mut saved_favorites = None;
    let mut onboarding_seen: Option<bool> = None;
    let mut first_run = false;
    // Absolute business indices for local merchant records are rebased when the
    // live catalog changes how many base businesses precede the local overlay.
    let saved_biz_base = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("catalog_biz_base="))
        .find_map(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let current_biz_base = catalog::business_base();
    let normalize_business = |idx: usize| -> usize {
        if saved_biz_base > 0 && idx >= saved_biz_base {
            current_biz_base + (idx - saved_biz_base)
        } else {
            idx
        }
    };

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
                "mono" | "monocromo" | "carbon" | "carbón" => state.theme_style = ThemeStyle::Mono,
                "color" | "crema" => state.theme_style = ThemeStyle::Color,
                "cobalt" | "cobalto" | "ultramar" | "azul" | "blue" => state.theme_style = ThemeStyle::Cobalt,
                "emerald" | "esmeralda" | "verde" | "matcha" | "oliva" => state.theme_style = ThemeStyle::Emerald,
                "sunset" | "atardecer" | "coral" | "terracota" => state.theme_style = ThemeStyle::Sunset,
                "violet" | "violeta" | "purple" | "cafe" | "café" => state.theme_style = ThemeStyle::Violet,
                "gray" | "grey" | "gris" | "neutral" | "neutro" | "blanco" | "negro"
                | "blanco-y-negro" | "byn" => state.theme_style = ThemeStyle::Gray,
                _ => {}
            },
            "appearance" => match lower.as_str() {
                "system" | "sistema" => state.appearance = Appearance::System,
                "light" | "claro" => state.appearance = Appearance::Light,
                "dark" | "oscuro" => state.appearance = Appearance::Dark,
                _ => {}
            },
            "accent" => {
                if let Some(accent) = AccentStyle::from_key(&lower) {
                    state.accent = accent;
                }
            }
            "motion" => match lower.as_str() {
                "reduced" | "reducido" | "reduce" => state.reduce_motion = true,
                "system" | "sistema" => state.reduce_motion = false,
                _ => {}
            },
            "experimental_aurora" => {
                if let Some(enabled) = parse_bool(&lower) {
                    state.experimental_aurora = enabled;
                }
            }
            "experimental_glass" => {
                if let Some(enabled) = parse_bool(&lower) {
                    state.experimental_glass = enabled;
                }
            }
            "experimental_metal" => {
                if let Some(enabled) = parse_bool(&lower) {
                    state.experimental_metal = enabled;
                }
            }
            "experimental_wow" => {
                if let Some(enabled) = parse_bool(&lower) {
                    state.experimental_wow = enabled;
                }
            }
            "developer_hud" => {
                if let Some(enabled) = parse_bool(&lower) {
                    state.developer_hud = enabled;
                }
            }
            "renderer" => {
                if let Some(mode) = parse_renderer_mode(&lower) {
                    state.renderer_mode = mode;
                }
            }
            "font_family" => {
                if let Some(family) = decode_font_family(value) {
                    state.font_family = family;
                }
            }
            "map_layer" => {
                if let Some(layer) = map_tiles::MapLayer::from_key(&lower) {
                    state.map_layer = layer;
                }
            }
            "map_detail" => {
                if let Some(detail) = map_tiles::MapDetail::from_key(&lower) {
                    state.map_detail = detail;
                }
            }
            "map_auto_fit" => {
                state.map_auto_fit =
                    !matches!(lower.as_str(), "0" | "false" | "off" | "manual");
            }
            "map_sync" => {
                state.map_sync_secs = match value.trim().parse::<u8>() {
                    Ok(5) => 5,
                    Ok(8) => 8,
                    Ok(20) => 20,
                    Ok(0) => 0,
                    _ => 8,
                };
            }
            // Legacy hardcoded-zone index: ignored; location is user-entered.
            "zone" => {}
            "location" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 3
                    && let Some(label) = hex_decode(parts[0])
                    && let (Ok(lat), Ok(lng)) =
                        (parts[1].parse::<f32>(), parts[2].parse::<f32>())
                    && location::valid_coords(lat, lng)
                {
                    let label = safe_text(&label, 120);
                    if !label.is_empty() {
                        state.user_location = Some(location::UserLocation { label, lat, lng });
                    }
                }
            }
            "sort" => {
                if let Ok(v) = value.parse::<usize>() {
                    state.sort = v.min(2);
                }
            }
            "merchant_business" => {
                let parts: Vec<&str> = value.split('|').collect();
                if (7..=11).contains(&parts.len()) && state.merchant.local_businesses.len() < 32 {
                    let id = parts[0].parse::<u32>().ok();
                    let owner = hex_decode(parts[1]).map(|v| safe_text(&v, 120));
                    let name = hex_decode(parts[2]).map(|v| safe_text(&v, 60));
                    let category = hex_decode(parts[3]).map(|v| safe_text(&v, 40));
                    let address = hex_decode(parts[4]).map(|v| safe_text(&v, 100));
                    let prep_minutes = parts[6].parse::<u32>().ok();
                    let lat = parts
                        .get(8)
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    let lng = parts
                        .get(9)
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    let image_url = parts
                        .get(10)
                        .and_then(|v| hex_decode(v))
                        .map(|v| safe_text(&v, 500))
                        .unwrap_or_default();
                    if let (Some(id), Some(owner), Some(name), Some(category), Some(address), Some(prep_minutes)) = (
                        id,
                        owner,
                        name,
                        category,
                        address,
                        prep_minutes,
                    ) {
                        let valid = !name.is_empty()
                            && !owner.is_empty()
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
                                cloud_id: None,
                                name,
                                category,
                                address,
                                prep_minutes: prep_minutes.clamp(5, 180),
                                paused: parts.get(7).is_some_and(|v| *v == "1"),
                                rating_avg: 0.0,
                                rating_count: 0,
                                lat: if lat.is_finite() { lat } else { 0.0 },
                                lng: if lng.is_finite() { lng } else { 0.0 },
                                image_url,
                            });
                            state.merchant.next_business_id = state
                                .merchant
                                .next_business_id
                                .max(id.saturating_add(1));
                        }
                    }
                }
            }
            "favorites" => saved_favorites = Some(value),
            "merchant_product" => {
                let parts: Vec<&str> = value.split('|').collect();
                if (7..=12).contains(&parts.len()) && state.merchant.products.len() < 256 {
                    let id = parts[0].parse::<u32>().ok();
                    let business_idx = parts[1].parse::<usize>().ok().map(normalize_business);
                    let name = hex_decode(parts[2]).map(|v| safe_text(&v, 80));
                    let description = hex_decode(parts[3]).map(|v| safe_text(&v, 400));
                    let category = hex_decode(parts[4]).map(|v| safe_text(&v, 60));
                    let price = parts[5].parse::<i64>().ok();
                    let available = parse_bool(parts[6]);
                    let sku = parts
                        .get(7)
                        .and_then(|v| hex_decode(v))
                        .map(|v| safe_text(&v, 40))
                        .unwrap_or_default();
                    let track_stock = parts.get(8).is_some_and(|v| *v == "1");
                    let stock = parts
                        .get(9)
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or(0)
                        .min(1_000_000);
                    let featured = parts.get(10).is_some_and(|v| *v == "1");
                    let image_url = parts
                        .get(11)
                        .and_then(|v| hex_decode(v))
                        .map(|v| safe_text(&v, 500))
                        .unwrap_or_default();
                    if let (Some(id), Some(business_idx), Some(name), Some(description), Some(category), Some(price), Some(available)) = (
                        id,
                        business_idx,
                        name,
                        description,
                        category,
                        price,
                        available,
                    ) {
                        let max_business = catalog::business_base()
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
                                sku,
                                track_stock,
                                stock,
                                featured,
                                image_url,
                            });
                            state.merchant.next_id = state
                                .merchant
                                .next_id
                                .max(id.saturating_add(1));
                        }
                    }
                }
            }
            "merchant_category" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 3 && state.merchant.categories.len() < 64 {
                    let id = parts[0].parse::<u32>().ok();
                    let business_idx = parts[1].parse::<usize>().ok().map(normalize_business);
                    let name = hex_decode(parts[2]).map(|v| safe_text(&v, 60));
                    if let (Some(id), Some(business_idx), Some(name)) = (id, business_idx, name) {
                        let max_business = catalog::business_base()
                            .saturating_add(state.merchant.local_businesses.len());
                        if !name.is_empty()
                            && business_idx < max_business
                            && state.merchant.categories.iter().all(|c| c.id != id)
                        {
                            state.merchant.categories.push(merchant::MerchantCategory {
                                id,
                                business_idx,
                                name,
                            });
                            state.merchant.next_category_id =
                                state.merchant.next_category_id.max(id.saturating_add(1));
                        }
                    }
                }
            }
            "merchant_promo" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 7 && state.merchant.promotions.len() < 128 {
                    let id = parts[0].parse::<u32>().ok();
                    let business_idx = parts[1].parse::<usize>().ok().map(normalize_business);
                    let code = hex_decode(parts[2]).map(|v| safe_text(&v, 20));
                    let kind = merchant::PromoKind::from_code(parts[3]);
                    let value = parts[4].parse::<i64>().ok();
                    let min_order = parts[5].parse::<i64>().ok();
                    let active = parse_bool(parts[6]);
                    if let (
                        Some(id),
                        Some(business_idx),
                        Some(code),
                        Some(kind),
                        Some(value),
                        Some(min_order),
                        Some(active),
                    ) = (id, business_idx, code, kind, value, min_order, active)
                    {
                        let max_business = catalog::business_base()
                            .saturating_add(state.merchant.local_businesses.len());
                        let valid = code.len() >= 3
                            && value >= 0
                            && min_order >= 0
                            && business_idx < max_business
                            && state.merchant.promotions.iter().all(|p| p.id != id);
                        if valid {
                            state.merchant.promotions.push(merchant::MerchantPromotion {
                                id,
                                business_idx,
                                code,
                                kind,
                                value,
                                min_order,
                                active,
                            });
                            state.merchant.next_promo_id = state
                                .merchant
                                .next_promo_id
                                .max(id.saturating_add(1));
                        }
                    }
                }
            }
            "merchant_hours" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 5 && state.merchant.hours.len() < 64 {
                    let business_idx = parts[0].parse::<usize>().ok().map(normalize_business);
                    let day = parts[1].parse::<u8>().ok();
                    let open = parse_bool(parts[2]);
                    let from = hex_decode(parts[3]).map(|v| safe_text(&v, 5));
                    let to = hex_decode(parts[4]).map(|v| safe_text(&v, 5));
                    if let (Some(business_idx), Some(day), Some(open), Some(from), Some(to)) =
                        (business_idx, day, open, from, to)
                    {
                        let max_business = catalog::business_base()
                            .saturating_add(state.merchant.local_businesses.len());
                        if day < 7
                            && business_idx < max_business
                            && state
                                .merchant
                                .hours
                                .iter()
                                .all(|h| h.business_idx != business_idx || h.day != day)
                        {
                            state.merchant.hours.push(merchant::DayHours {
                                business_idx,
                                day,
                                open,
                                from: if from.is_empty() { "09:00".to_string() } else { from },
                                to: if to.is_empty() { "18:00".to_string() } else { to },
                            });
                        }
                    }
                }
            }
            "merchant_team" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 5 && state.merchant.team.len() < 64 {
                    let id = parts[0].parse::<u32>().ok();
                    let business_idx = parts[1].parse::<usize>().ok().map(normalize_business);
                    let name = hex_decode(parts[2]).map(|v| safe_text(&v, 60));
                    let role = merchant::TeamRole::from_code(parts[3]);
                    let active = parse_bool(parts[4]);
                    if let (Some(id), Some(business_idx), Some(name), Some(role), Some(active)) =
                        (id, business_idx, name, role, active)
                    {
                        let max_business = catalog::business_base()
                            .saturating_add(state.merchant.local_businesses.len());
                        if !name.is_empty()
                            && business_idx < max_business
                            && state.merchant.team.iter().all(|m| m.id != id)
                        {
                            state.merchant.team.push(merchant::TeamMember {
                                id,
                                business_idx,
                                name,
                                role,
                                active,
                            });
                            state.merchant.next_team_id =
                                state.merchant.next_team_id.max(id.saturating_add(1));
                        }
                    }
                }
            }
            "merchant_order_stage" => {
                if let Some((number_hex, stage)) = value.split_once('|')
                    && let Some(number) = hex_decode(number_hex)
                    && let Ok(stage) = stage.parse::<u8>()
                {
                    let number = safe_text(&number, 40);
                    if !number.is_empty() && state.merchant.order_stages.len() < 512 {
                        if let Some(entry) = state
                            .merchant
                            .order_stages
                            .iter_mut()
                            .find(|(n, _)| n == &number)
                        {
                            entry.1 = stage.min(3);
                        } else {
                            state.merchant.order_stages.push((number, stage.min(3)));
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
            // Legacy manual couriers and sample fleets are intentionally
            // ignored: real couriers come only from the Fleet Node.
            "agency_sample" | "agency_courier" => {}
            "agency_invite" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 5 {
                    let id = parts[0].parse::<u32>().ok();
                    let label = hex_decode(parts[1]).map(|v| safe_text(&v, 40));
                    let created_at = parts[2].parse::<u64>().ok();
                    let expires_at = parts[3].parse::<u64>().ok();
                    let revoked_at = parse_optional_ts(parts[4]);
                    if let (
                        Some(id),
                        Some(label),
                        Some(created_at),
                        Some(expires_at),
                        Some(revoked_at),
                    ) = (id, label, created_at, expires_at, revoked_at)
                    {
                        if !label.is_empty()
                            && state.agency.invites.iter().all(|invite| invite.id != id)
                        {
                            push_capped(
                                &mut state.agency.invites,
                                agency_ops::Invite {
                                    id,
                                    label,
                                    created_at,
                                    expires_at,
                                    revoked_at,
                                },
                                agency_ops::MAX_INVITES,
                            );
                        }
                    }
                }
            }
            "agency_invite_seq" => {
                if let Ok(seq) = value.parse::<u32>()
                    && seq >= 1
                {
                    state.agency.next_invite_id = state.agency.next_invite_id.max(seq);
                }
            }
            "agency_incident" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 9 {
                    let id = parts[0].parse::<u32>().ok();
                    let courier_id = parts[1].parse::<u32>().ok();
                    let severity = agency_ops::IncidentSeverity::from_code(parts[2]);
                    let category = agency_ops::IncidentCategory::from_code(parts[3]);
                    let description = hex_decode(parts[4]).map(|v| safe_text(&v, 280));
                    let status = agency_ops::IncidentStatus::from_code(parts[5]);
                    let created_at = parts[6].parse::<u64>().ok();
                    let resolved_at = parse_optional_ts(parts[7]);
                    let resolution = hex_decode(parts[8]).map(|v| safe_text(&v, 240));
                    if let (
                        Some(id),
                        Some(courier_id),
                        Some(severity),
                        Some(category),
                        Some(description),
                        Some(status),
                        Some(created_at),
                        Some(resolved_at),
                        Some(resolution),
                    ) = (
                        id,
                        courier_id,
                        severity,
                        category,
                        description,
                        status,
                        created_at,
                        resolved_at,
                        resolution,
                    ) {
                        if !description.is_empty()
                            && state
                                .agency
                                .incidents
                                .iter()
                                .all(|incident| incident.id != id)
                        {
                            push_capped(
                                &mut state.agency.incidents,
                                agency_ops::Incident {
                                    id,
                                    courier_id,
                                    severity,
                                    category,
                                    description,
                                    status,
                                    created_at,
                                    resolved_at,
                                    resolution,
                                },
                                agency_ops::MAX_INCIDENTS,
                            );
                        }
                    }
                }
            }
            "agency_incident_seq" => {
                if let Ok(seq) = value.parse::<u32>()
                    && seq >= 1
                {
                    state.agency.next_incident_id = state.agency.next_incident_id.max(seq);
                }
            }
            "agency_audit" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 7 {
                    let id = parts[0].parse::<u32>().ok();
                    let at = parts[1].parse::<u64>().ok();
                    let actor = hex_decode(parts[2]).map(|v| safe_text(&v, 120));
                    let role = agency_ops::FleetRole::from_code(parts[3]);
                    let action = agency_ops::AuditAction::from_code(parts[4]);
                    let target = hex_decode(parts[5]).map(|v| safe_text(&v, 80));
                    let reason =
                        hex_decode(parts[6]).map(|v| safe_text(&v, agency_ops::MAX_REASON_CHARS));
                    if let (
                        Some(id),
                        Some(at),
                        Some(actor),
                        Some(role),
                        Some(action),
                        Some(target),
                        Some(reason),
                    ) = (id, at, actor, role, action, target, reason)
                    {
                        if !actor.is_empty()
                            && state.agency.audit.iter().all(|event| event.id != id)
                        {
                            push_capped(
                                &mut state.agency.audit,
                                agency_ops::AuditEvent {
                                    id,
                                    at,
                                    actor,
                                    role,
                                    action,
                                    target,
                                    reason,
                                },
                                agency_ops::MAX_AUDIT,
                            );
                        }
                    }
                }
            }
            "agency_audit_seq" => {
                if let Ok(seq) = value.parse::<u32>()
                    && seq >= 1
                {
                    state.agency.next_audit_id = state.agency.next_audit_id.max(seq);
                }
            }
            "agency_retention" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 4 {
                    let audit_days = parts[0].parse::<u32>().ok();
                    let incident_days = parts[1].parse::<u32>().ok();
                    let last_applied_at = parse_optional_ts(parts[2]);
                    let last_removed = parts[3].parse::<u32>().ok();
                    if let (
                        Some(audit_days),
                        Some(incident_days),
                        Some(last_applied_at),
                        Some(last_removed),
                    ) = (audit_days, incident_days, last_applied_at, last_removed)
                    {
                        state.agency.retention.audit_days = audit_days.clamp(
                            agency_ops::RETENTION_MIN_DAYS,
                            agency_ops::RETENTION_MAX_DAYS,
                        );
                        state.agency.retention.incident_days = incident_days.clamp(
                            agency_ops::RETENTION_MIN_DAYS,
                            agency_ops::RETENTION_MAX_DAYS,
                        );
                        state.agency.retention.last_applied_at = last_applied_at;
                        state.agency.retention.last_removed = last_removed.min(1_000_000);
                    }
                }
            }
            "agency_retention_scope" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() == 6 {
                    let flags: Option<Vec<bool>> =
                        parts.iter().map(|part| parse_bool(part)).collect();
                    if let Some(flags) = flags {
                        state.agency.retention_scope = agency_ops::RetentionScope {
                            locations: flags[0],
                            sessions: flags[1],
                            invites: flags[2],
                            events: flags[3],
                            audit: flags[4],
                            incidents: flags[5],
                        };
                    }
                }
            }
            "agency_diagnostics" => {
                if let Ok(value) = value.parse::<u64>() {
                    state.agency.diagnostics_last = if value == 0 { None } else { Some(value) };
                }
            }
            "onboarding_seen" => onboarding_seen = parse_bool(&lower),
            "auto_update" => {
                if let Some(enabled) = parse_bool(&lower) {
                    state.updater.auto_check = enabled;
                }
            }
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
    // Sequence counters always move past the highest parsed id, regardless of
    // record order in the file.
    if let Some(max) = state.agency.invites.iter().map(|invite| invite.id).max() {
        state.agency.next_invite_id = state.agency.next_invite_id.max(max.saturating_add(1));
    }
    if let Some(max) = state.agency.incidents.iter().map(|incident| incident.id).max() {
        state.agency.next_incident_id = state
            .agency
            .next_incident_id
            .max(max.saturating_add(1));
    }
    if let Some(max) = state.agency.audit.iter().map(|event| event.id).max() {
        state.agency.next_audit_id = state.agency.next_audit_id.max(max.saturating_add(1));
    }
    state.agency.next_invite_id = state.agency.next_invite_id.max(1);
    state.agency.next_incident_id = state.agency.next_incident_id.max(1);
    state.agency.next_audit_id = state.agency.next_audit_id.max(1);
    merchant::sync_catalog(state);
    // The favorites line can precede the local catalog records in older files.
    if let Some(saved) = saved_favorites {
        state.favorites.clear();
        state.favorite_ids.clear();
        let mut count = 0usize;
        for token in saved.split(',').map(str::trim) {
            if let Some(raw) = token.strip_prefix("product:") {
                if raw.is_empty() || raw.len() > 128 {
                    continue;
                }
                if !state.favorite_ids.iter().any(|id| id == raw) {
                    state.favorite_ids.push(raw.to_string());
                    count += 1;
                }
            } else {
                let idx = if let Some(raw) = token.strip_prefix("local:") {
                    let Ok(id) = raw.parse::<u32>() else { continue };
                    let Some(pos) = state.local_product_ids.iter().position(|&v| v == id) else { continue };
                    catalog::product_base() + pos
                } else {
                    // Legacy numeric positional references from older prefs files.
                    let Ok(idx) = token.parse::<usize>() else { continue };
                    idx
                };
                if idx < catalog::products().len() && !state.favorites.contains(&idx) {
                    state.favorites.push(idx);
                    count += 1;
                }
            }
            if count == 64 {
                break;
            }
        }
        state.migrate_favorites_to_ids();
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

/// Coalesce interactive polls. Encoding the entire merchant catalog and Fleet
/// audit on every animation tick costs far more than comparing the saved text.
/// A trailing wake covers the last edit and on_quit flushes immediately.
pub(crate) fn poll_autosave(state: &mut State, tx: &mut rune::Tx) {
    let now = std::time::Instant::now();
    if let Some(when) = state.next_prefs_check
        && when > now
    {
        tx.wake_after(when - now);
        return;
    }
    state.next_prefs_check = Some(now + std::time::Duration::from_millis(400));
    autosave(state);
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
    use crate::agency;

    #[test]
    fn encode_round_trips_through_apply() {
        let mut state = State::default();
        state.theme_style = ThemeStyle::Color;
        state.appearance = Appearance::Dark;
        state.user_location = Some(location::UserLocation {
            label: "Casa".to_string(),
            lat: 9.9912,
            lng: -83.0341,
        });
        state.sort = 2;
        state.favorites = vec![3, 7, 42];

        let encoded = encode(&state);
        let mut loaded = State::default();
        apply_text(&mut loaded, &encoded);

        assert_eq!(loaded.theme_style, ThemeStyle::Color);
        assert_eq!(loaded.appearance, Appearance::Dark);
        assert_eq!(loaded.user_location, state.user_location);
        assert_eq!(loaded.sort, 2);
        assert_eq!(loaded.favorites, vec![3, 7, 42]);
        assert!(!loaded.onboarding);
    }

    #[test]
    fn map_preferences_round_trip_and_validate() {
        let mut state = State::default();
        state.map_layer = map_tiles::MapLayer::Streets;
        state.map_detail = map_tiles::MapDetail::Close;
        state.map_auto_fit = false;
        state.map_sync_secs = 20;
        let encoded = encode(&state);
        let mut loaded = State::default();
        apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.map_layer, map_tiles::MapLayer::Streets);
        assert_eq!(loaded.map_detail, map_tiles::MapDetail::Close);
        assert!(!loaded.map_auto_fit);
        assert_eq!(loaded.map_sync_secs, 20);

        let mut bogus = State::default();
        apply_text(
            &mut bogus,
            "map_layer=nope\nmap_detail=nope\nmap_auto_fit=maybe\nmap_sync=999\n",
        );
        assert_eq!(bogus.map_layer, map_tiles::MapLayer::Minimal);
        assert_eq!(bogus.map_detail, map_tiles::MapDetail::Neighborhood);
        assert!(bogus.map_auto_fit);
        assert_eq!(bogus.map_sync_secs, 8);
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
        assert!(state.user_location.is_none(), "legacy hardcoded zone ignored");
        assert_eq!(state.sort, 2);
        assert!(!encode(&state).contains("negocio_business="));
        assert_eq!(state.favorites, vec![3, 7]);
        assert!(!state.onboarding, "no first_run key means no auto-open");
    }

    #[test]
    fn stable_product_favorite_tokens_keep_unknown_ids_and_legacy_indices() {
        let mut state = State::default();
        apply_text(
            &mut state,
            "favorites=product:missing-product,3,product:,2\n",
        );
        assert_eq!(state.favorites, vec![3, 2]);
        assert_eq!(state.favorite_ids, vec!["missing-product".to_string()]);
        assert!(encode(&state).contains("favorites=product:missing-product,3,2"));
    }

    #[test]
    fn product_id_favorites_resolve_and_round_trip_with_live_catalog() {
        use crate::catalog::{RemoteBusinessInput, RemoteProductInput, clear_live, set_live};
        set_live(
            vec![RemoteBusinessInput {
                id: "biz-coffee".into(),
                name: "Cafe Central".into(),
                city: "Limon".into(),
                category: "Comercios".into(),
                prep_minutes: 15,
                rating: 4.5,
                rating_count: 3,
                address: "Limon".into(),
                lat: 9.99,
                lng: -83.03,
                image_url: None,
                is_open: Some(true),
            }],
            vec![RemoteProductInput {
                id: "prod-coffee".into(),
                business_id: "biz-coffee".into(),
                name: "Cafe Negro".into(),
                description: String::new(),
                price: 2500,
                business: "Cafe Central".into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            }],
        );
        let mut state = State::default();
        assert!(state.toggle_favorite(0));
        assert!(state.favorites.is_empty(), "server favorite lives in stable ids");
        assert_eq!(state.favorite_ids, vec!["prod-coffee".to_string()]);
        let encoded = encode(&state);
        assert!(encoded.contains("favorites=product:prod-coffee"));

        let mut loaded = State::default();
        apply_text(&mut loaded, &encoded);
        assert_eq!(loaded.favorite_ids, vec!["prod-coffee".to_string()]);
        assert_eq!(loaded.favorite_indices(), vec![0]);
        assert!(loaded.is_favorite(0));
        assert_eq!(loaded.favorite_product_ids(), vec!["prod-coffee".to_string()]);
        clear_live();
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
    fn auto_update_preference_round_trips_through_apply() {
        let mut state = State::default();
        state.updater.auto_check = false;
        let encoded = encode(&state);
        assert!(encoded.contains("auto_update=false"));
        let mut restored = State::default();
        apply_text(&mut restored, &encoded);
        assert!(!restored.updater.auto_check);

        let mut bogus = State {
            updater: {
                let mut updater = crate::updater::UpdaterState::default();
                updater.auto_check = false;
                updater
            },
            ..State::default()
        };
        apply_text(&mut bogus, "auto_update=maybe\n");
        assert!(!bogus.updater.auto_check, "invalid value ignored");
    }

    #[test]
    fn renderer_preference_round_trips_and_parses_at_startup() {
        let mut state = State::default();
        state.renderer_mode = RendererMode::CpuOnly;
        let encoded = encode(&state);
        assert!(encoded.contains("renderer=cpu"));
        let mut restored = State::default();
        apply_text(&mut restored, &encoded);
        assert_eq!(restored.renderer_mode, RendererMode::CpuOnly);

        assert_eq!(renderer_mode_in("renderer=auto\n"), RendererMode::Auto);
        assert_eq!(renderer_mode_in("renderer=cpu\n"), RendererMode::CpuOnly);
        assert_eq!(renderer_mode_in("renderer=bogus\n"), RendererMode::Auto);

        let mut bogus = State {
            renderer_mode: RendererMode::CpuOnly,
            ..State::default()
        };
        apply_text(&mut bogus, "renderer=warp\n");
        assert_eq!(bogus.renderer_mode, RendererMode::CpuOnly, "invalid ignored");
    }

    #[test]
    fn font_family_preference_round_trips_and_parses_at_startup() {
        let mut state = State::default();
        state.font_family = "Segoe UI".to_string();
        let encoded = encode(&state);
        assert!(encoded.contains("font_family="));
        let mut restored = State::default();
        apply_text(&mut restored, &encoded);
        assert_eq!(restored.font_family, "Segoe UI");

        // Plain legacy-style values and whitespace are tolerated on read.
        assert_eq!(
            font_family_in("font_family=Consolas\n").as_deref(),
            Some("Consolas")
        );
        let hex = hex_encode("Cascadia Mono");
        assert_eq!(
            font_family_in(&format!("font_family={hex}\n")).as_deref(),
            Some("Cascadia Mono")
        );
        assert_eq!(font_family_in("font_family=   \n"), None);

        let mut bad = State {
            font_family: "Inter".to_string(),
            ..State::default()
        };
        apply_text(&mut bad, "font_family=\n");
        assert_eq!(bad.font_family, "Inter", "empty value ignored");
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
            sku: "CAS-001".to_string(),
            track_stock: true,
            stock: 5,
            featured: true,
            image_url: String::new(),
        });
        state.merchant.next_id = 4;
        state.merchant.local_businesses.push(merchant::LocalBusiness {
            id: 7,
            owner_email: "duena@lumon.cr".to_string(),
            cloud_id: None,
            name: "Panadería La Marina".to_string(),
            category: "Panadería".to_string(),
            address: "Avenida 2".to_string(),
            prep_minutes: 30,
            paused: false,
            rating_avg: 0.0,
            rating_count: 0,
            lat: 0.0,
            lng: 0.0,
            image_url: String::new(),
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
        assert_eq!(business.prep_minutes, 30);
        assert_eq!(loaded.merchant.next_business_id, 8);
        assert_eq!(catalog::businesses().len(), catalog::business_base() + 1);

        assert_eq!(loaded.agency.owner.as_deref(), Some("courier@lumon.cr"));
        assert_eq!(loaded.agency.name, "Agencia Limón");
        assert!(!loaded.agency.sample, "sample fleets are never persisted");
        assert!(loaded.agency.couriers.is_empty(), "manual couriers are not persisted");
        assert!(!encoded.contains("agency_courier="));
        assert!(!encoded.contains("agency_sample="));
    }

    #[test]
    fn legacy_manual_courier_prefs_are_ignored() {
        let mut loaded = State::default();
        apply_text(
            &mut loaded,
            "agency_owner=636f7572696572406c756d6f6e2e6372\nagency_name=4167656e636961204c696d6f6e\nagency_sample=1\nagency_courier=1|416e6120526f6a6173|0|available|18|2|1|15|9.9900|-83.0300\n",
        );
        assert!(loaded.agency.owner.is_some());
        assert_eq!(loaded.agency.name, "Agencia Limon");
        assert!(loaded.agency.couriers.is_empty());
        assert!(!loaded.agency.sample);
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
