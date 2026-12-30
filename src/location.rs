//! Map-based location selection — Limón, Costa Rica.
//!
//! The stitched OpenStreetMap raster (z14 tiles, cropped to 768×310) covers a
//! known lon/lat box; geographic points are projected to fractional positions
//! inside that box and drawn as absolutely-positioned pins over the image.

use rune::{
    Align, Color, Curve, Easing, El, ScrollSpec, TextEdit, TextStyle, Transition, col, el,
    icon, row, text, text_input,
};

use crate::State;
use crate::catalog;
use crate::icons::{
    ARROW_RIGHT_ICON, CHECK_ICON, LOCATE_ICON, MAP_PIN_ICON, SEARCH_ICON, X_ICON,
};
use crate::theme::{self, Tokens};
use crate::view::interactive;

/// User-entered location. No hardcoded zone presets.
#[derive(Clone, Debug, PartialEq)]
pub struct UserLocation {
    pub label: String,
    pub lat: f32,
    pub lng: f32,
}

/// Editable fields for the location modal.
pub struct LocationDraft {
    pub label: TextEdit,
    pub lat: TextEdit,
    pub lng: TextEdit,
    pub error: Option<String>,
    /// Independent viewport for the interactive location-modal map.
    pub map_center: Option<(f32, f32)>,
    pub map_zoom: u8,
    pub map_drag_start: Option<(f64, f64)>,
    /// True when the label came from geocoding/device/map click rather than
    /// being typed by the user, so a new map click may replace it.
    pub label_auto: bool,
    /// Label text the draft coordinates were last resolved for (geocode or
    /// device). The full-map gate offers confirmation only while this still
    /// matches the visible label, so editing the text re-searches.
    pub resolved_label: Option<String>,
}

impl Default for LocationDraft {
    fn default() -> Self {
        Self {
            label: TextEdit::default(),
            lat: TextEdit::default(),
            lng: TextEdit::default(),
            error: None,
            map_center: None,
            map_zoom: MAP_DEFAULT_ZOOM,
            map_drag_start: None,
            label_auto: false,
            resolved_label: None,
        }
    }
}

// Bounds of the bundled `map-limon.webp` (rows 135-445 of the stitched z14 tiles).
const LON_WEST: f32 = -83.0786133;
const LON_EAST: f32 = -83.0126953;
const LAT_SOUTH: f32 = 9.97451;
const LAT_NORTH: f32 = 10.00072;

const MAP_RADIUS: f32 = 16.0;
const MAP_MIN_ZOOM: u8 = 11;
const MAP_DEFAULT_ZOOM: u8 = 14;
/// Label written when a map click chooses a point and no place name exists yet.
/// A reverse geocode response may replace it while the modal stays open.
pub(crate) const MAP_PICK_LABEL: &str = "Ubicación en el mapa";

/// Great-circle distance in kilometres between two WGS84 points (haversine).
pub fn distance_km(lat1: f32, lng1: f32, lat2: f32, lng2: f32) -> f32 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let to_rad = |deg: f32| (deg as f64).to_radians();
    let dlat = to_rad(lat2) - to_rad(lat1);
    let dlng = to_rad(lng2) - to_rad(lng1);
    let a = (dlat / 2.0).sin().powi(2)
        + to_rad(lat1).cos() * to_rad(lat2).cos() * (dlng / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
    (EARTH_RADIUS_KM * c) as f32
}

/// Project a lat/lng into fractional (x, y) coordinates of the map image.
pub(crate) fn map_frac(lat: f32, lng: f32) -> (f32, f32) {
    let x = (lng - LON_WEST) / (LON_EAST - LON_WEST);
    let y = (LAT_NORTH - lat) / (LAT_NORTH - LAT_SOUTH);
    (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
}

fn parse_coord(raw: &str) -> Option<f32> {
    raw.trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

pub fn valid_coords(lat: f32, lng: f32) -> bool {
    (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lng)
        && (lat != 0.0 || lng != 0.0)
}

fn draft_coords(state: &State) -> Option<(f32, f32)> {
    let lat = parse_coord(&state.location_draft.lat.text)?;
    let lng = parse_coord(&state.location_draft.lng.text)?;
    valid_coords(lat, lng).then_some((lat, lng))
}

pub fn user_point(s: &State) -> Option<(f32, f32)> {
    s.user_location
        .as_ref()
        .map(|location| (location.lat, location.lng))
}

pub fn user_label(s: &State) -> String {
    s.user_location
        .as_ref()
        .map(|location| location.label.clone())
        .unwrap_or_else(|| "Elegir ubicación".to_string())
}

/// Prefill the modal from the current location and open it.
pub fn open_modal(state: &mut State) {
    let mut draft = LocationDraft::default();
    if let Some(location) = &state.user_location {
        draft.label.replace_text(location.label.clone());
        draft.lat.replace_text(format!("{:.6}", location.lat));
        draft.lng.replace_text(format!("{:.6}", location.lng));
    }
    state.location_draft = draft;
    state.location_modal = true;
}

/// Validate and apply the user-entered location; keeps the modal open on error.
pub fn apply_draft(state: &mut State) -> bool {
    let label = state.location_draft.label.text.trim().to_string();
    let lat = parse_coord(&state.location_draft.lat.text);
    let lng = parse_coord(&state.location_draft.lng.text);
    let error = if label.is_empty() {
        Some("Ingresa una dirección o nombre de lugar.".to_string())
    } else if label.chars().count() > 120 {
        Some("La ubicación admite hasta 120 caracteres.".to_string())
    } else {
        match (lat, lng) {
            (Some(lat), Some(lng)) if valid_coords(lat, lng) => None,
            (Some(_), Some(_)) => Some(
                "Latitud debe estar entre -90 y 90 y longitud entre -180 y 180.".to_string(),
            ),
            _ => Some("Ingresa latitud y longitud válidas.".to_string()),
        }
    };
    if let Some(error) = error {
        state.location_draft.error = Some(error);
        return false;
    }
    state.user_location = Some(UserLocation {
        label,
        lat: lat.unwrap(),
        lng: lng.unwrap(),
    });
    // The map-home viewport follows the saved user location again and closes
    // any business detail card left open for the previous area.
    state.home_map_center = None;
    state.home_map_zoom = crate::map_home::DEFAULT_ZOOM;
    state.home_map_drag_start = None;
    state.home_map_business = None;
    state.home_map_card_open = true;
    state.location_draft.error = None;
    state.location_modal = false;
    state.location_setup = false;
    state.location_setup_map_open = false;
    true
}

/// Called after an asynchronous geocode/device-location result filled the
/// draft while the clean post-login location gate is open on its input stage:
/// applies and saves automatically so the gate can transition into the app.
/// On the full-map stage the result only centers/pins the map; the user
/// confirms it (Enter / Usar) or picks another point with a click.
pub fn autosave_setup_if_ready(state: &mut State) -> bool {
    if state.location_setup && !state.location_setup_map_open && !state.location_modal {
        apply_draft(state)
    } else {
        false
    }
}

/// Stage one of the location gate: pressing Enter on a non-empty address
/// opens the full-window map and starts geocoding that address.
pub fn submit_setup_search(state: &mut State) {
    let query = state.location_draft.label.text.trim().to_string();
    if query.is_empty() {
        state.location_draft.error =
            Some("Escribe una dirección o lugar para buscarlo.".to_string());
        return;
    }
    state.location_draft.error = None;
    state.location_setup_map_open = true;
    crate::cloud::geocode_user_location(state);
    crate::cloud::ensure_map(state);
}

/// Opens the full-window map stage directly (without a text search).
pub fn open_setup_map(state: &mut State) {
    state.location_draft.error = None;
    state.location_setup_map_open = true;
    crate::cloud::ensure_map(state);
}

/// Submit from the floating input over the full map: a resolved search result
/// confirms and enters the app; new/edited text searches again.
pub fn submit_setup_map_input(state: &mut State) {
    let label = state.location_draft.label.text.trim().to_string();
    let resolved = draft_coords(state).is_some()
        && state.location_draft.resolved_label.as_deref() == Some(label.as_str());
    if resolved {
        let _ = apply_draft(state);
    } else {
        crate::cloud::geocode_user_location(state);
    }
}

fn picking_location(state: &State) -> bool {
    state.location_modal || state.location_setup
}

/// Fallback map center for the bundled Limón raster when no location exists.
pub(crate) fn map_bounds_center() -> (f32, f32) {
    (
        (LAT_NORTH + LAT_SOUTH) / 2.0,
        (LON_EAST + LON_WEST) / 2.0,
    )
}

/// Real map focus point: business draft/business for Negocio, otherwise the
/// user-entered location (or the raster center when empty).
pub fn business_point(s: &State) -> Option<(f32, f32)> {
    let lat = parse_coord(&s.merchant.business_draft.lat.text)?;
    let lng = parse_coord(&s.merchant.business_draft.lng.text)?;
    valid_coords(lat, lng).then_some((lat, lng))
}

pub fn map_focus(s: &State) -> (f32, f32) {
    if s.role == crate::Role::Negocio && let Some(point) = business_point(s) {
        return point;
    }
    if s.role == crate::Role::Negocio
        && let Some(idx) = crate::merchant::owned_business_index(s)
        && let Some(business) = catalog::businesses().get(idx)
        && (business.lat != 0.0 || business.lng != 0.0)
    {
        return (business.lat, business.lng);
    }
    if s.location_modal && let Some((lat, lng)) = draft_coords(s) {
        return (lat, lng);
    }
    if let Some(location) = &s.user_location {
        return (location.lat, location.lng);
    }
    map_bounds_center()
}

pub fn focus_px(lat: f32, lng: f32, z: u8) -> (f64, f64) {
    let scale = (1u64 << z) as f64 * 256.0;
    let x = (lng as f64 + 180.0) / 360.0 * scale;
    let lat_rad = (lat as f64).clamp(-85.0511, 85.0511).to_radians();
    let y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0
        * scale;
    (x, y)
}

pub(crate) fn lat_lng_from_px(x: f64, y: f64, z: u8) -> (f32, f32) {
    let scale = (1u64 << z) as f64 * 256.0;
    let lng = x / scale * 360.0 - 180.0;
    let n = std::f64::consts::PI - 2.0 * std::f64::consts::PI * y / scale;
    let lat = n.sinh().atan().to_degrees();
    (lat as f32, lng as f32)
}

/// Center of the currently displayed map viewport (after pan/zoom), independent from
/// the selected point.
pub fn map_view_center(s: &State) -> (f32, f32) {
    if s.role == crate::Role::Negocio
        && let Some(center) = s.merchant.map_center
    {
        return center;
    }
    map_focus(s)
}

/// Whether the map is in merchant location-picking mode (business setup or edit).
pub fn map_picking(s: &State) -> bool {
    s.role == crate::Role::Negocio
        && (s.merchant.business_edit_open
            || crate::merchant::owned_business_index(s).is_none())
}

/// WCAG contrast ratio between two opaque colours (1..=21).
fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (la, lb) = (a.luminance(), b.luminance());
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Focus point for the location modal map: valid draft coordinates, else the
/// saved user location, else the centre of the bundled Limón raster.
pub fn location_focus(s: &State) -> (f32, f32) {
    if let Some((lat, lng)) = draft_coords(s) {
        return (lat, lng);
    }
    if let Some(location) = &s.user_location {
        return (location.lat, location.lng);
    }
    map_bounds_center()
}

/// Viewport centre of the location modal map (after dragging), independent of
/// the point currently picked in the draft fields.
pub fn location_view_center(s: &State) -> (f32, f32) {
    s.location_draft
        .map_center
        .unwrap_or_else(|| location_focus(s))
}

/// Logical zoom for the location modal map.
pub fn location_view_zoom(s: &State) -> u8 {
    s.location_draft
        .map_zoom
        .clamp(MAP_MIN_ZOOM, s.map_layer.max_display_zoom())
}

/// Convert a fractional click point inside the map viewport to coordinates.
fn pick_lat_lng(view_lat: f32, view_lng: f32, z: u8, fx: f32, fy: f32) -> (f32, f32) {
    let (cx, cy) = focus_px(view_lat, view_lng, z);
    let wx = cx + (fx as f64 - 0.5) * 768.0;
    let wy = cy + (fy as f64 - 0.5) * 310.0;
    lat_lng_from_px(wx, wy, z)
}

/// Set the draft coordinates from a map click. Existing labels are preserved;
/// an empty label gets a temporary placeholder and, when online, a reverse
/// geocode that replaces it with the nearest address.
pub(crate) fn pick_location_draft(state: &mut State, lat: f32, lng: f32) {
    let lat = lat.clamp(-85.0511, 85.0511);
    let lng = lng.clamp(-180.0, 180.0);
    state.location_draft.lat.replace_text(format!("{lat:.6}"));
    state.location_draft.lng.replace_text(format!("{lng:.6}"));
    state.location_draft.error = None;
    let label = state.location_draft.label.text.trim().to_string();
    let needs_place = label.is_empty()
        || state.location_draft.label_auto
        || label == MAP_PICK_LABEL;
    if needs_place {
        state.location_draft.label_auto = true;
        if label.is_empty() || label != MAP_PICK_LABEL {
            state.location_draft.label.replace_text(MAP_PICK_LABEL);
        }
        if state.cloud.enabled {
            crate::cloud::reverse_geocode_user_location(state, lat, lng);
        }
    }
}

/// Apply a reverse-geocoded place name only if the user has not typed a
/// custom label and the picked point is still the one that was requested.
pub(crate) fn apply_reverse_geocode(state: &mut State, lat: f32, lng: f32, raw: &str) {
    if !picking_location(state) {
        return;
    }
    let current = state.location_draft.label.text.trim().to_string();
    if !state.location_draft.label_auto
        && !current.is_empty()
        && current != MAP_PICK_LABEL
    {
        return;
    }
    let Some((draft_lat, draft_lng)) = draft_coords(state) else {
        return;
    };
    if (draft_lat - lat).abs() > 0.0002 || (draft_lng - lng).abs() > 0.0002 {
        return;
    }
    let short = raw
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(", ");
    if !short.is_empty() {
        state.location_draft.label.replace_text(short);
        state.location_draft.label_auto = true;
    }
}

fn location_map_wheel(state: &mut State, e: rune::WheelEvent, _tx: &mut rune::Tx) -> bool {
    if !picking_location(state) || e.dy == 0.0 {
        return false;
    }
    let current = location_view_zoom(state);
    let max_z = state.map_layer.max_display_zoom();
    let next = if e.dy < 0.0 {
        (current + 1).min(max_z)
    } else {
        current.saturating_sub(1).max(MAP_MIN_ZOOM)
    };
    if next != current {
        state.location_draft.map_zoom = next;
        crate::cloud::ensure_map(state);
    }
    // Keep the wheel over the map from scrolling the modal body.
    true
}

fn location_map_drag(state: &mut State, d: &mut rune::Drag, _tx: &mut rune::Tx) {
    if !picking_location(state) {
        return;
    }
    let z = location_view_zoom(state);
    match d.phase {
        rune::Phase::Down => {
            let (view_lat, view_lng) = location_view_center(state);
            let (cx, cy) = focus_px(view_lat, view_lng, z);
            state.location_draft.map_drag_start = Some((cx, cy));
        }
        rune::Phase::Move => {
            if d.w > 0.0
                && d.h > 0.0
                && let Some((start_cx, start_cy)) = state.location_draft.map_drag_start
            {
                let dx = (d.dx / d.w) as f64 * 768.0;
                let dy = (d.dy / d.h) as f64 * 310.0;
                let (lat, lng) = lat_lng_from_px(start_cx - dx, start_cy - dy, z);
                state.location_draft.map_center = Some((lat, lng));
                crate::cloud::ensure_map(state);
            }
        }
        rune::Phase::Up => {
            let start = state.location_draft.map_drag_start.take();
            if d.cancelled() {
                if let Some((start_cx, start_cy)) = start {
                    let (lat, lng) = lat_lng_from_px(start_cx, start_cy, z);
                    state.location_draft.map_center = Some((lat, lng));
                }
                crate::cloud::ensure_map(state);
                return;
            }
            let moved = d.dx.abs() + d.dy.abs();
            if moved < 6.0 && d.w > 0.0 && d.h > 0.0 {
                let (view_lat, view_lng) = location_view_center(state);
                // The map viewport uses the same 768:310 projection at every
                // size: on the full-window map it is scaled to cover (cropped
                // on one axis), so convert the click through that cover rect.
                let scale = (d.w as f64 / 768.0).max(d.h as f64 / 310.0);
                let map_w = 768.0 * scale;
                let map_h = 310.0 * scale;
                let off_x = (d.w as f64 - map_w) * 0.5;
                let off_y = (d.h as f64 - map_h) * 0.5;
                let fx = ((d.x as f64 - off_x) / map_w).clamp(0.0, 1.0) as f32;
                let fy = ((d.y as f64 - off_y) / map_h).clamp(0.0, 1.0) as f32;
                let (lat, lng) = pick_lat_lng(view_lat, view_lng, z, fx, fy);
                state.location_draft.map_center = Some((view_lat, view_lng));
                pick_location_draft(state, lat, lng);
                // The location gate autosaves a map pick and enters the app.
                if state.location_setup {
                    let _ = apply_draft(state);
                }
            }
            crate::cloud::ensure_map(state);
        }
    }
}

fn business_map_wheel(state: &mut State, e: rune::WheelEvent, _tx: &mut rune::Tx) -> bool {
    if state.role != crate::Role::Negocio || !(e.mods.ctrl || e.mods.cmd) {
        return false;
    }
    if e.dy < 0.0 {
        let max_z = state.map_layer.max_display_zoom();
        state.merchant.map_zoom = (state.merchant.map_zoom + 1).min(max_z);
    } else if e.dy > 0.0 {
        state.merchant.map_zoom = state.merchant.map_zoom.saturating_sub(1).max(11);
    } else {
        return false;
    }
    crate::cloud::ensure_map(state);
    true
}

fn business_map_drag(state: &mut State, d: &mut rune::Drag, _tx: &mut rune::Tx) {
    if state.role != crate::Role::Negocio {
        return;
    }
    let z = state
        .merchant
        .map_zoom
        .clamp(11, state.map_layer.max_display_zoom());
    match d.phase {
        rune::Phase::Down => {
            let (view_lat, view_lng) = map_view_center(state);
            let (cx, cy) = focus_px(view_lat, view_lng, z);
            state.merchant.map_drag_start = Some((cx, cy));
            state.merchant.map_pan = (0.0, 0.0);
        }
        rune::Phase::Move => {
            if d.w > 0.0
                && d.h > 0.0
                && let Some((start_cx, start_cy)) = state.merchant.map_drag_start
            {
                let dx = (d.dx / d.w) as f64 * 768.0;
                let dy = (d.dy / d.h) as f64 * 310.0;
                let (lat, lng) = lat_lng_from_px(start_cx - dx, start_cy - dy, z);
                state.merchant.map_center = Some((lat, lng));
                crate::cloud::ensure_map(state);
            }
        }
        rune::Phase::Up => {
            let start = state.merchant.map_drag_start;
            if d.cancelled() {
                if let Some((start_cx, start_cy)) = start {
                    let (lat, lng) = lat_lng_from_px(start_cx, start_cy, z);
                    state.merchant.map_center = Some((lat, lng));
                }
                state.merchant.map_pan = (0.0, 0.0);
                state.merchant.map_drag_start = None;
                crate::cloud::ensure_map(state);
                return;
            }
            let moved = d.dx.abs() + d.dy.abs();
            if moved < 6.0 && map_picking(state) && d.w > 0.0 && d.h > 0.0 {
                let (view_lat, view_lng) = map_view_center(state);
                let (lat, lng) = pick_lat_lng(view_lat, view_lng, z, d.x / d.w, d.y / d.h);
                state
                    .merchant
                    .business_draft
                    .lat
                    .replace_text(format!("{lat:.6}"));
                state
                    .merchant
                    .business_draft
                    .lng
                    .replace_text(format!("{lng:.6}"));
                state.merchant.finding_address = None;
                state.merchant.business_draft.error = None;
                state.merchant.map_center = Some((view_lat, view_lng));
            }
            state.merchant.map_pan = (0.0, 0.0);
            state.merchant.map_drag_start = None;
            crate::cloud::ensure_map(state);
        }
    }
}

fn map_zoom_button(
    key: &'static str,
    label: &'static str,
    glyph: &'static str,
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(on_press)
            .child(text(glyph).font(theme::NUMERIC).color(t.text)),
    )
}

fn location_zoom_in(state: &mut State) {
    let max_z = state.map_layer.max_display_zoom();
    state.location_draft.map_zoom = (location_view_zoom(state) + 1).min(max_z);
    crate::cloud::ensure_map(state);
}

fn location_zoom_out(state: &mut State) {
    state.location_draft.map_zoom = location_view_zoom(state)
        .saturating_sub(1)
        .max(MAP_MIN_ZOOM);
    crate::cloud::ensure_map(state);
}

fn business_zoom_in(state: &mut State) {
    let max_z = state.map_layer.max_display_zoom();
    state.merchant.map_zoom = (state.merchant.map_zoom + 1).min(max_z);
    crate::cloud::ensure_map(state);
}

fn business_zoom_out(state: &mut State) {
    state.merchant.map_zoom = state.merchant.map_zoom.saturating_sub(1).max(11);
    crate::cloud::ensure_map(state);
}

fn zoom_controls(
    key: &'static str,
    in_key: &'static str,
    out_key: &'static str,
    t: &Tokens,
    zoom_in: fn(&mut State),
    zoom_out: fn(&mut State),
) -> El {
    col()
        .key(key)
        .absolute_frac(0.94, 0.12)
        .gap(6.0)
        .child(map_zoom_button(in_key, "Acercar mapa", "+", t, zoom_in))
        .child(map_zoom_button(out_key, "Alejar mapa", "−", t, zoom_out))
}

/// Map card: OSM raster + city pill + business pins + selected-zone pin with a
/// pulsing ring + hairline frame + attribution row. Business maps are
/// interactive for Negocio; preview maps stay static.
pub fn map_panel(s: &State, t: &Tokens, _show_businesses: bool) -> El {
    map_panel_inner(s, t, false)
}

/// Interactive map used inside the location modal for every role: drag to pan,
/// wheel or the +/- controls to zoom, click to pick the draft point.
pub fn location_map_panel(s: &State, t: &Tokens) -> El {
    map_panel_inner(s, t, true)
}

fn map_panel_inner(s: &State, t: &Tokens, location_mode: bool) -> El {
    let (focus_lat, focus_lng) = if location_mode {
        location_focus(s)
    } else {
        map_focus(s)
    };
    let (view_lat, view_lng) = if location_mode {
        location_view_center(s)
    } else {
        map_view_center(s)
    };
    let business_draft = !location_mode && map_picking(s);
    let owned_business = !location_mode
        && (s.role == crate::Role::Negocio
            && crate::merchant::owned_business_index(s).is_some_and(|idx| {
                catalog::businesses()
                    .get(idx)
                    .is_some_and(|b| b.lat != 0.0 || b.lng != 0.0)
            })
            || business_draft);
    let focus_is_business = owned_business;
    let draft_pin = if location_mode {
        draft_coords(s).map(|(lat, lng)| {
            let label = s.location_draft.label.text.trim();
            (
                lat,
                lng,
                if label.is_empty() {
                    "Ubicación seleccionada".to_string()
                } else {
                    label.to_string()
                },
            )
        })
    } else {
        None
    };
    let user_pin = if location_mode {
        draft_pin.clone()
    } else if owned_business {
        None
    } else {
        s.user_location
            .as_ref()
            .map(|location| (location.lat, location.lng, location.label.clone()))
    };
    let focus_name = if location_mode {
        let label = s.location_draft.label.text.trim();
        if label.is_empty() {
            "Sin ubicación".to_string()
        } else {
            label.to_string()
        }
    } else if owned_business {
        if business_draft {
            let name = s.merchant.business_draft.name.text.trim();
            if name.is_empty() {
                "Ubicación del negocio".to_string()
            } else {
                name.to_string()
            }
        } else {
            crate::merchant::owned_business_index(s)
                .and_then(|idx| catalog::businesses().get(idx).cloned())
                .map(|b| b.name.to_string())
                .unwrap_or_else(|| "Negocio".to_string())
        }
    } else {
        user_pin
            .as_ref()
            .map(|(_, _, label)| label.clone())
            .unwrap_or_else(|| "Sin ubicación".to_string())
    };
    let max_z = s.map_layer.max_display_zoom();
    let z = if location_mode {
        location_view_zoom(s)
    } else if s.role == crate::Role::Negocio {
        s.merchant.map_zoom.clamp(11, max_z)
    } else {
        15u8.min(max_z)
    };
    let view = crate::map_tiles::TileView::centered(view_lat, view_lng, z);
    let tile_mode = view.has_tiles(s);
    let (cx, cy) = focus_px(view_lat, view_lng, z);
    let start_x = cx - 768.0 / 2.0;
    let start_y = cy - 310.0 / 2.0;
    let project = |lat: f32, lng: f32| -> (f32, f32) {
        if tile_mode {
            return view.project(lat, lng);
        }
        let (wx, wy) = focus_px(lat, lng, z);
        (
            ((wx - start_x) / 768.0) as f32,
            ((wy - start_y) / 310.0) as f32,
        )
    };

    let map = el()
        .key("osm-map")
        .w_full()
        .aspect_ratio(768.0 / 310.0)
        .radius(MAP_RADIUS)
        .clip_rounded(MAP_RADIUS)
        .fill(t.control_strong);
    let mut map: El = view.layer(map, s, "map", "map-img");

    let pin_point = if location_mode {
        draft_pin.clone()
    } else if business_draft {
        business_point(s).map(|(lat, lng)| (lat, lng, focus_name.clone()))
    } else if focus_is_business {
        Some((focus_lat, focus_lng, focus_name.clone()))
    } else {
        user_pin.clone()
    };
    if let Some((pin_lat, pin_lng, pin_label)) = pin_point {
        let (zx, zy) = project(pin_lat, pin_lng);
        let label = if focus_is_business {
            format!("Ubicación real · {pin_label}")
        } else {
            format!("Ubicación del usuario · {pin_label}")
        };
        map = map.child(
            el().key("zone-pin")
                .inert()
                .absolute_frac(zx, zy)
                .offset(-11.0, -11.0)
                .size(22.0, 22.0)
                .radius(11.0)
                .center()
                .fill(t.panel)
                .border(2.0, t.accent)
                .label(label.clone())
                .help(label)
                .child(el().size(8.0, 8.0).radius(4.0).fill(t.accent)),
        );
    }

    // City label and hairline frame sit over the raster but never steal hover
    // from the business pins underneath.
    let pill_text = if location_mode {
        "Arrastra · scroll para zoom · clic para fijar".to_string()
    } else if focus_is_business {
        if map_picking(s) {
            if business_point(s).is_some() { "Punto seleccionado" } else { "Elige un punto en el mapa" }.to_string()
        } else {
            "Ubicación real".to_string()
        }
    } else if user_pin.is_some() {
        "Ubicación".to_string()
    } else {
        "Sin ubicación".to_string()
    };
    let city_pill = row()
        .key("map-city-pill")
        .absolute(10.0, 10.0)
        .h(26.0)
        .px(10.0)
        .radius(13.0)
        .center_y()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .inert()
        .child(text(pill_text).font(theme::CHIP_SUB).color(t.text));

    let frame = el()
        .key("map-border")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(MAP_RADIUS)
        .border(1.0, t.panel_border)
        .inert();

    let caption = row()
        .key("map-caption")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text(s.map_layer.attribution())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
        .child(
            text(if business_draft { String::new() } else { focus_name })
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .max_w(140.0)
                .truncate(),
        );

    let mut map = map
        .child(city_pill)
        .child(frame)
        .touch_drags_at_once();
    if location_mode {
        map = map
            .on_wheel(location_map_wheel)
            .on_drag(location_map_drag);
    } else if s.role == crate::Role::Negocio {
        map = map
            .on_wheel(business_map_wheel)
            .on_drag(business_map_drag);
    }

    let controls = if location_mode {
        Some(zoom_controls(
            "location-map-zoom-controls",
            "location-map-zoom-in",
            "location-map-zoom-out",
            t,
            location_zoom_in,
            location_zoom_out,
        ))
    } else if s.role == crate::Role::Negocio {
        Some(zoom_controls(
            "map-zoom-controls",
            "map-zoom-in",
            "map-zoom-out",
            t,
            business_zoom_in,
            business_zoom_out,
        ))
    } else {
        None
    };
    let mut map_final = map;
    if let Some(controls) = controls {
        map_final = map_final.child(controls);
    }

    col()
        .key("map-panel")
        .w_full()
        .gap(6.0)
        .child(map_final)
        .child(caption)
}

/// Compact user-location row used by surfaces that are not the modal.
pub fn user_location_row(s: &State, t: &Tokens) -> El {
    let label = user_label(s);
    let has_location = s.user_location.is_some();
    row()
        .key("user-location-row")
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().size(34.0, 34.0)
                .radius(10.0)
                .fill(t.accent_soft)
                .center()
                .child(icon(&MAP_PIN_ICON, 16.0).color(t.accent_text)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text("Ubicación")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                )
                .child(
                    text(label)
                        .key("user-location-label")
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate(),
                ),
        )
        .child(interactive(
            row()
                .key("user-location-change")
                .role("button")
                .label("Cambiar ubicación")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(32.0)
                .px(12.0)
                .radius(16.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| open_modal(state))
                .child(
                    text(if has_location { "Cambiar" } else { "Definir" })
                        .font(theme::TAB_LABEL)
                        .color(t.text),
                ),
        ))
}

fn close_button(t: &Tokens) -> El {
    interactive(
        el().key("location-close")
            .role("button")
            .label("Cerrar")
            .help("Cerrar")
            .help_keys(["Esc"])
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.location_modal = false)
            .child(icon(&X_ICON, 15.0).color(t.text)),
    )
}

fn location_input(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    value: &TextEdit,
    t: &Tokens,
    edit: fn(&mut State) -> Option<&mut TextEdit>,
) -> El {
    text_input(value, theme::BODY)
        .key(key)
        .label(label)
        .placeholder(placeholder, t.text_secondary)
        .color(t.text)
        .align_y(Align::Center)
        .grow(1.0)
        .shrink()
        .h(40.0)
        .single_line()
        .on_edit_opt(edit)
}

/// Manual coordinate edits recenter the map on the new point.
fn edit_location_lat(state: &mut State) -> Option<&mut TextEdit> {
    state.location_draft.map_center = None;
    Some(&mut state.location_draft.lat)
}

fn edit_location_lng(state: &mut State) -> Option<&mut TextEdit> {
    state.location_draft.map_center = None;
    Some(&mut state.location_draft.lng)
}

/// Typing a place name marks the label as user-owned so map clicks keep it.
fn edit_location_label(state: &mut State) -> Option<&mut TextEdit> {
    state.location_draft.label_auto = false;
    Some(&mut state.location_draft.label)
}

fn location_draft_summary(s: &State, t: &Tokens) -> El {
    let label = s.location_draft.label.text.trim();
    let lat = parse_coord(&s.location_draft.lat.text);
    let lng = parse_coord(&s.location_draft.lng.text);
    let copy = match (label.is_empty(), lat, lng) {
        (false, Some(lat), Some(lng)) => {
            format!(
                "{} · Lat {:.4} · Lon {:.4}",
                label,
                lat,
                lng
            )
        }
        _ => "Completa la dirección o nombre y las coordenadas.".to_string(),
    };
    row()
        .key("location-draft-summary")
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().key("location-summary-icon")
                .size(34.0, 34.0)
                .radius(17.0)
                .fill(t.accent_soft)
                .center()
                .child(icon(&MAP_PIN_ICON, 16.0).color(t.accent_text)),
        )
        .child(
            col()
                .key("location-summary-copy")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(copy)
                        .key("location-summary-copy-text")
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .wrap(),
                )
,
        )
}

fn setup_error_pill(message: &str, width: Option<f32>, t: &Tokens) -> El {
    let mut bar = row()
        .key("location-setup-error")
        .role("alert")
        .px(12.0)
        .py(9.0)
        .radius(12.0)
        .fill(t.danger_soft)
        .border(1.0, t.danger)
        .border_layout()
        .child(
            text(message.to_string())
                .font(theme::CHIP_TITLE)
                .color(t.danger)
                .wrap(),
        );
    if let Some(width) = width {
        bar = bar.w(width);
    } else {
        bar = bar.w_full();
    }
    bar
}

fn setup_input_stage(s: &State, t: &Tokens, window_w: f32) -> El {
    let input_w = (window_w * 0.46).clamp(420.0, 620.0);
    let input_style = TextStyle::new(17.0, 400.0).lh(24.0);

    let search = row()
        .key("location-setup-search-row")
        .w_full()
        .h(60.0)
        .pl(18.0)
        .pr(7.0)
        .gap(10.0)
        .radius(20.0)
        .continuous_corners()
        .center_y()
        .fill(t.panel)
        .border(1.0, t.control_border.alpha(0.42))
        .border_layout()
        .focus_within_ring(2.0, 0.0, t.focus)
        .focus_within_ring_except("location-setup-search")
        .child(icon(&SEARCH_ICON, 19.0).color(t.text_secondary))
        .child(
            text_input(&s.location_draft.label, input_style)
                .key("location-setup-input")
                .label("Dirección o lugar")
                .placeholder("Escribe tu dirección o lugar…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .h(44.0)
                .single_line()
                .on_edit_opt(edit_location_label)
                  .on_submit(|state: &mut State, tx: &mut rune::Tx| {
                    submit_setup_search(state);
                    if state.location_setup_map_open {
                        tx.focus("location-setup-map-input", false);
                    }
                }),
        )
        .child(interactive(
            row()
                .key("location-setup-search")
                .role("button")
                .label("Buscar y abrir el mapa")
                .help("Buscar esta dirección y abrir el mapa")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(46.0)
                .px(18.0)
                .gap(6.0)
                .radius(16.0)
                .continuous_corners()
                .center_y()
                .fill(t.accent)
                .border(1.0, t.accent)
                .border_layout()
                .hover_fill(t.accent_hover)
                .hover_border(t.accent_hover)
                .press_fill(t.accent_press)
                  .on_press(|state: &mut State, tx: &mut rune::Tx| {
                        submit_setup_search(state);
                        if state.location_setup_map_open {
                            tx.focus("location-setup-map-input", false);
                        }
                    })
                .child(text("Buscar").font(theme::BUTTON).color(t.on_accent))
                .child(icon(&ARROW_RIGHT_ICON, 15.0).color(t.on_accent)),
        ));

    let mut content = col()
        .key("location-setup-input-content")
        .w(input_w)
        .gap(12.0)
        .items_center()
        .child(search);
    if let Some(error) = &s.location_draft.error {
        content = content.child(setup_error_pill(error, None, t));
    }
    content = content
        .child(
            text("Escribe tu dirección y presiona Enter para abrir el mapa.")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .w_full()
                .align(Align::Center),
        )
        .child(interactive(
            row()
                .key("location-setup-open-map")
                .role("button")
                .label("Elegir en el mapa")
                .help("Abrir el mapa y elegir tu ubicación con un clic")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(36.0)
                .px(13.0)
                .gap(6.0)
                .radius(18.0)
                .continuous_corners()
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .hover(t.hover)
                .hover_fill(t.control_strong)
                .press(t.press)
                  .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    open_setup_map(state);
                    tx.focus("location-setup-map-input", false);
                })
                .child(icon(&MAP_PIN_ICON, 14.0).color(t.text_secondary))
                .child(text("Elegir en el mapa").font(theme::TAB_LABEL).color(t.text)),
        ));

    col()
        .key("location-setup-input-stage")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .pb(24.0)
        .child(content)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.28, Easing::EASE_OUT),
            Curve::tween(0.22, Easing::EASE_OUT),
        )
}

fn setup_full_map(s: &State, t: &Tokens, window_w: f32, window_h: f32) -> El {
    let (view_lat, view_lng) = location_view_center(s);
    let z = location_view_zoom(s);
    let view = crate::map_tiles::TileView::centered(view_lat, view_lng, z);
    // Same 768:310 projection at every size, scaled to cover the whole window
    // (cropped on one axis) so the existing tile fetcher stays in sync.
    let scale = (window_w as f64 / 768.0).max(window_h as f64 / 310.0);
    let map_w = (768.0 * scale) as f32;
    let map_h = (310.0 * scale) as f32;
    let off_x = (window_w - map_w) * 0.5;
    let off_y = (window_h - map_h) * 0.5;

    let map_base = el()
        .key("location-setup-fullmap-canvas")
        .absolute(off_x, off_y)
        .w(map_w)
        .h(map_h)
        .fill(t.control_strong);
    let mut map_layer = view.layer(
        map_base,
        s,
        "location-setup-map",
        "location-setup-map-fallback",
    );
    if let Some((lat, lng)) = draft_coords(s) {
        let (px, py) = view.project(lat, lng);
        map_layer = map_layer.child(
            el().key("location-setup-pin")
                .inert()
                .absolute_frac(px, py)
                .offset(-15.0, -15.0)
                .size(30.0, 30.0)
                .radius(15.0)
                .continuous_corners()
                .center()
                .fill(t.accent)
                .border(2.0, t.panel)
                .border_layout()
                .shadow(4.0, 12.0, theme::shadow(t).alpha(0.55))
                .child(el().size(9.0, 9.0).radius(4.5).fill(t.on_accent)),
        );
    }

    let zoom = col()
        .key("location-setup-zoom-controls")
        .pin(None, None, Some(22.0), Some(70.0))
        .gap(6.0)
        .child(map_zoom_button(
            "location-setup-zoom-in",
            "Acercar mapa",
            "+",
            t,
            location_zoom_in,
        ))
        .child(map_zoom_button(
            "location-setup-zoom-out",
            "Alejar mapa",
            "−",
            t,
            location_zoom_out,
        ));
    let attribution = row()
        .key("location-setup-attribution")
        .inert()
        .pin(Some(20.0), None, None, Some(20.0))
        .h(26.0)
        .px(10.0)
        .center_y()
        .radius(13.0)
        .continuous_corners()
        .fill(t.panel.alpha(0.92))
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text(s.map_layer.attribution())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );

    el().key("location-setup-fullmap")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.control_strong)
        .clip_rounded(0.0)
        .child(map_layer)
        .child(zoom)
        .child(attribution)
        .touch_drags_at_once()
        .on_wheel(location_map_wheel)
        .on_drag(location_map_drag)
}

fn setup_map_stage(
    s: &State,
    t: &Tokens,
    window_w: f32,
    window_h: f32,
    reduced_motion: bool,
) -> El {
    let dark = t.canvas.luminance() < 0.5;
    let box_w = (window_w * 0.46).clamp(420.0, 640.0);
    let ready = draft_coords(s).is_some()
        && s.location_draft.resolved_label.as_deref()
            == Some(s.location_draft.label.text.trim());
    let input_style = TextStyle::new(16.0, 400.0).lh(22.0);

    let action_label = if ready {
        "Usar esta ubicación"
    } else {
        "Buscar ubicación"
    };
    let action = interactive(
        el().key("location-setup-map-search")
            .role("button")
            .label(action_label)
            .help(action_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .size(44.0, 44.0)
            .radius(22.0)
            .continuous_corners()
            .center()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| submit_setup_map_input(state))
            .child(
                icon(
                    if ready { &CHECK_ICON } else { &ARROW_RIGHT_ICON },
                    16.0,
                )
                .color(t.on_accent),
            ),
    );

    let input_box = row()
        .key("location-setup-map-box")
        .w(box_w)
        .h(58.0)
        .radius(22.0)
        .continuous_corners()
        .clip_rounded(22.0)
        .border(1.0, t.text.alpha(0.16))
        .border_layout()
        .shadow(10.0, 28.0, theme::shadow(t).alpha(0.65))
        .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.25).contrast(1.02))
        .child(
            crate::rune_fx::liquid_glass_surface(t, dark, !reduced_motion, 0.95)
                .key("location-setup-glass")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full(),
        )
        .child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .pl(18.0)
                .pr(7.0)
                .gap(9.0)
                .center_y()
                .child(
                    icon(&SEARCH_ICON, 18.0)
                        .color(if dark { t.text } else { t.text }),
                )
                .child(
                    text_input(&s.location_draft.label, input_style)
                        .key("location-setup-map-input")
                        .label("Dirección o lugar")
                        .placeholder("Buscar otra dirección…", t.text.alpha(0.62))
                        .color(t.text)
                        .align_y(Align::Center)
                        .grow(1.0)
                        .min_w(0.0)
                        .shrink()
                        .h(42.0)
                        .single_line()
                        .on_edit_opt(edit_location_label)
                        .on_submit(|state: &mut State, _tx: &mut rune::Tx| {
                            submit_setup_map_input(state);
                        }),
                )
                .child(action),
        );

    let mut overlay = col()
        .key("location-setup-float")
        .absolute(0.0, 18.0)
        .w_full()
        .items_center()
        .gap(8.0)
        .child(input_box);
    if let Some(error) = &s.location_draft.error {
        overlay = overlay.child(setup_error_pill(error, Some(box_w), t));
    } else if ready {
        let label = s.location_draft.label.text.trim().to_string();
        overlay = overlay.child(
            row()
                .key("location-setup-result")
                .w(box_w)
                .h(42.0)
                .px(12.0)
                .gap(8.0)
                .radius(16.0)
                .continuous_corners()
                .center_y()
                .fill(t.panel.alpha(0.94))
                .border(1.0, t.panel_border)
                .border_layout()
                .shadow(4.0, 12.0, theme::shadow(t).alpha(0.50))
                .child(icon(&MAP_PIN_ICON, 15.0).color(t.accent_text))
                .child(
                    text(label.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(label),
                )
                .child(interactive(
                    row()
                        .key("location-setup-confirm")
                        .role("button")
                        .label("Usar esta ubicación")
                        .help("Guardar esta ubicación y entrar a la app")
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, t.focus)
                        .h(30.0)
                        .px(11.0)
                        .gap(4.0)
                        .radius(15.0)
                        .continuous_corners()
                        .center_y()
                        .fill(t.accent)
                        .border(1.0, t.accent)
                        .border_layout()
                        .hover_fill(t.accent_hover)
                        .press_fill(t.accent_press)
                        .on_press(|state: &mut State| {
                            let _ = apply_draft(state);
                        })
                        .child(text("Usar").font(theme::TAB_LABEL).color(t.on_accent)),
                )),
        );
    } else {
        overlay = overlay.child(
            row()
                .key("location-setup-map-hint")
                .h(30.0)
                .px(12.0)
                .center_y()
                .radius(15.0)
                .continuous_corners()
                .fill(t.panel.alpha(0.90))
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text("Toca el mapa para fijar tu ubicación")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    }

    col()
        .key("location-setup-map-stage")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.control_strong)
        .transition(Transition::opacity().combined(Transition::scale(1.03)))
        .transition_motion(
            Curve::tween(0.34, Easing::EASE_OUT),
            Curve::tween(0.24, Easing::EASE_OUT),
        )
        .child(setup_full_map(s, t, window_w, window_h))
        .child(overlay)
}

/// Clean full-window post-login location gate. Stage one is only the centered
/// address input on a clean canvas. Pressing Enter (or Buscar) transitions to
/// stage two: a full-window interactive map with the input box floating inside
/// as a glossy liquid-glass control. A resolved address centers/pins the map;
/// confirming it or clicking the map autosaves and enters the app.
pub fn setup_overlay(
    s: &State,
    t: &Tokens,
    window_w: f32,
    window_h: f32,
    trailing_inset: f32,
) -> El {
    let stage = if s.location_setup_map_open {
        setup_map_stage(s, t, window_w, window_h, s.reduce_motion)
    } else {
        setup_input_stage(s, t, window_w)
    };
    let drag = row()
        .key("location-setup-drag")
        .absolute(0.0, 0.0)
        .w_full()
        .h(if s.location_setup_map_open { 18.0 } else { 40.0 })
        .pr(trailing_inset.max(12.0))
        .window_drag();

    let mut root = col()
        .key("location-setup")
        .role("dialog")
        .label("Elegir ubicación")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.canvas)
        .clip_rounded(0.0)
        .modal_trap()
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.28, Easing::EASE_OUT),
            Curve::tween(0.30, Easing::EASE_OUT),
        )
        .child(stage)
        .child(drag);
    if crate::host_mode::is_shell_hosted() {
        // Keep the caption controls inside the modal trap so Rune hit-testing
        // accepts them over the full-window location gate.
        root = root.child(
            row()
                .key("location-setup-window-controls")
                .pin(None, Some(8.0), Some(8.0), None)
                .child(crate::view::window_controls_colored(t, t.text)),
        );
    }
    root
}

/// User-input location modal: map, address/place, lat/lng, geocode helper and
/// Cancelar / Usar esta ubicación footer. No hardcoded zones.
pub fn location_modal(s: &State, t: &Tokens, window_h: f32) -> El {
    let header = row()
        .key("location-header")
        .w_full()
        .h(60.0)
        .px(18.0)
        .center_y()
        .justify_between()
        .child(
            text("Ubicación")
                .font(theme::SECTION_TITLE)
                .color(t.text),
        )
        .child(close_button(t));

    let mut form = col()
        .key("location-form")
        .w_full()
        .gap(10.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Dirección o lugar").font(theme::CARD_TITLE).color(t.text))
                .child(
                    row()
                        .w_full()
                        .radius(14.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .focus_within_ring(1.5, 0.0, t.focus)
                        .px(13.0)
                        .py(4.0)
                        .child(location_input(
                            "location-label",
                            "Dirección o lugar",
                            "Ej. 200 m norte de la iglesia…",
                            &s.location_draft.label,
                            t,
                            edit_location_label,
                        )),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(180.0)
                        .gap(6.0)
                        .child(text("Latitud").font(theme::CARD_TITLE).color(t.text))
                        .child(
                            row()
                                .w_full()
                                .radius(14.0)
                                .fill(t.control)
                                .border(1.0, t.panel_border)
                                .border_layout()
                                .focus_within_ring(1.5, 0.0, t.focus)
                                .px(13.0)
                                .py(4.0)
                                .child(location_input(
                                    "location-lat",
                                    "Latitud",
                                    "9.990700",
                                    &s.location_draft.lat,
                                    t,
                                    edit_location_lat,
                                )),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(180.0)
                        .gap(6.0)
                        .child(text("Longitud").font(theme::CARD_TITLE).color(t.text))
                        .child(
                            row()
                                .w_full()
                                .radius(14.0)
                                .fill(t.control)
                                .border(1.0, t.panel_border)
                                .border_layout()
                                .focus_within_ring(1.5, 0.0, t.focus)
                                .px(13.0)
                                .py(4.0)
                                .child(location_input(
                                    "location-lng",
                                    "Longitud",
                                    "-83.035900",
                                    &s.location_draft.lng,
                                    t,
                                    edit_location_lng,
                                )),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .center_y()
                .gap(8.0)
                .child(interactive(
                    row()
                        .key("location-geocode")
                        .role("button")
                        .label("Buscar dirección")
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, t.focus)
                        .h(36.0)
                        .px(14.0)
                        .gap(6.0)
                        .radius(18.0)
                        .center_y()
                        .fill(t.panel)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .hover(t.hover)
                        .press(t.press)
                        .on_press(|state: &mut State| crate::cloud::geocode_user_location(state))
                        .child(icon(&LOCATE_ICON, 14.0).color(t.text_secondary))
                        .child(
                            text("Buscar dirección")
                                .font(theme::TAB_LABEL)
                                .color(t.text),
                        ),
                ))
                .child(interactive(
                    row()
                        .key("location-use-device")
                        .role("button")
                        .label("Usar mi ubicación")
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, t.focus)
                        .h(36.0)
                        .px(14.0)
                        .gap(6.0)
                        .radius(18.0)
                        .center_y()
                        .fill(t.panel)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .hover(t.hover)
                        .press(t.press)
                        .on_press(|state: &mut State| crate::cloud::request_device_location(state))
                        .child(icon(&LOCATE_ICON, 14.0).color(t.text_secondary))
                        .child(
                            text("Usar mi ubicación")
                                .font(theme::TAB_LABEL)
                                .color(t.text),
                        ),
                ))
                .child(
                    text("Escribe una dirección, usa tu ubicación o elige en el mapa.")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .wrap()
                        .grow(1.0)
                        .min_w(180.0),
                ),
        );
    if let Some(error) = &s.location_draft.error {
        form = form.child(
            row()
                .key("location-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }
    form = form.child(location_draft_summary(s, t));

    let body = col()
        .key("location-body-wrap")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .px(18.0)
        .child(
            col()
                .key("location-body")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .gap(10.0)
                .child(location_map_panel(s, t))
                .child(form),
        );

    let cancel = interactive(
        row()
            .key("location-cancel")
            .role("button")
            .label("Cancelar")
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .h(44.0)
            .px(18.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.location_modal = false)
            .child(text("Cancelar").font(theme::BUTTON).color(t.text)),
    );

    let apply = interactive(
        row()
            .key("location-apply")
            .role("button")
            .label("Usar esta ubicación")
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .default_button()
            .h(44.0)
            .px(20.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .fill(t.accent)
            .hover_fill(if contrast_ratio(t.on_accent, t.accent_hover) >= 4.5 {
                t.accent_hover
            } else {
                t.accent
            })
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| {
                let _ = apply_draft(state);
            })
            .child(
                text("Usar esta ubicación")
                    .font(theme::BUTTON)
                    .color(t.on_accent),
            ),
    );

    let footer = row()
        .key("location-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .gap(8.0)
        .justify_end()
        .child(cancel)
        .child(apply);

    let dialog = col()
        .key("location-dialog")
        .role("dialog")
        .label("Elegir ubicación")
        .w(660.0)
        .h((window_h - 32.0).min(680.0))
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 44.0, theme::shadow(t))
        .clip_rounded(20.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .modal_tx(true, |state: &mut State, _tx| state.location_modal = false)
        .on_escape(|state: &mut State, _tx: &mut rune::Tx| state.location_modal = false)
        .child(header)
        .child(body)
        .child(footer);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_fractions_stay_inside_visible_margin() {
        let center = map_bounds_center();
        let shops = catalog::businesses();
        let points = std::iter::once(map_frac(center.0, center.1)).chain(
            shops
                .iter()
                .map(|business| map_frac(business.lat, business.lng)),
        );
        for (x, y) in points {
            assert!(
                (0.06..=0.94).contains(&x) && (0.06..=0.94).contains(&y),
                "map point ({x:.4}, {y:.4}) sits outside the visible crop margin"
            );
        }
    }
}

#[cfg(test)]
mod user_location_tests {
    use super::*;

    #[test]
    fn user_location_requires_input_and_validates_coordinates() {
        let mut state = State::default();
        open_modal(&mut state);
        assert!(state.location_modal);
        assert!(!apply_draft(&mut state));
        assert!(state.location_draft.error.is_some());
        state.location_draft.label.replace_text("Casa");
        state.location_draft.lat.replace_text("9,9912");
        state.location_draft.lng.replace_text("-83,0341");
        assert!(apply_draft(&mut state));
        assert!(!state.location_modal);
        let location = state.user_location.clone().expect("location saved");
        assert_eq!(location.label, "Casa");
        assert!((location.lat - 9.9912).abs() < 1e-4);
        assert!((location.lng + 83.0341).abs() < 1e-4);
        assert_eq!(user_label(&state), "Casa");
        assert_eq!(user_point(&state), Some((location.lat, location.lng)));

        open_modal(&mut state);
        state.location_draft.label.replace_text("Fuera de rango");
        state.location_draft.lat.replace_text("95");
        state.location_draft.lng.replace_text("-83");
        assert!(!apply_draft(&mut state));
        assert!(state.location_modal);
        assert!(state.location_draft.error.is_some());
    }

    #[test]
    fn map_click_sets_placeholder_and_reverse_geocode_only_fills_it() {
        let mut state = State::default();
        state.location_modal = true;
        pick_location_draft(&mut state, 9.9912, -83.0341);
        let picked_lat: f32 = state.location_draft.lat.text.parse().unwrap();
        let picked_lng: f32 = state.location_draft.lng.text.parse().unwrap();
        assert!((picked_lat - 9.9912).abs() < 1e-5);
        assert!((picked_lng + 83.0341).abs() < 1e-5);
        assert_eq!(state.location_draft.label.text, MAP_PICK_LABEL);

        // A stale reverse-geocode response for another point is ignored.
        apply_reverse_geocode(&mut state, 9.9900, -83.0341, "Limón, Costa Rica");
        assert_eq!(state.location_draft.label.text, MAP_PICK_LABEL);
        apply_reverse_geocode(
            &mut state,
            9.9912,
            -83.0341,
            "Calle 1, Limón, Costa Rica, 70101",
        );
        assert_eq!(
            state.location_draft.label.text,
            "Calle 1, Limón, Costa Rica"
        );

        // An auto-resolved label is replaced on the next map pick...
        pick_location_draft(&mut state, 9.9930, -83.0300);
        assert_eq!(state.location_draft.label.text, MAP_PICK_LABEL);
        assert!(state.location_draft.label_auto);
        apply_reverse_geocode(&mut state, 9.9930, -83.0300, "Otro, Lugar");
        assert_eq!(state.location_draft.label.text, "Otro, Lugar");

        // ... while a user-typed label is preserved and stays user-owned.
        state.location_draft.label.replace_text("Casa");
        let _ = edit_location_label(&mut state);
        assert!(!state.location_draft.label_auto);
        pick_location_draft(&mut state, 9.9950, -83.0200);
        assert_eq!(state.location_draft.label.text, "Casa");
        assert!(!state.location_draft.label_auto);
        let final_lat: f32 = state.location_draft.lat.text.parse().unwrap();
        assert!((final_lat - 9.9950).abs() < 1e-5);
    }
}
