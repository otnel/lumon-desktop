//! Map-based location selection — Limón, Costa Rica.
//!
//! The stitched OpenStreetMap raster (z14 tiles, cropped to 768×310) covers a
//! known lon/lat box; geographic points are projected to fractional positions
//! inside that box and drawn as absolutely-positioned pins over the image.

use rune::{
    Align, Color, Curve, Easing, El, ScrollSpec, SurfaceFit, TextEdit, Transition, col, el, icon,
    row, text, text_input,
};

use crate::State;
use crate::catalog;
use crate::icons::{LOCATE_ICON, MAP_PIN_ICON, X_ICON};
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
#[derive(Default)]
pub struct LocationDraft {
    pub label: TextEdit,
    pub lat: TextEdit,
    pub lng: TextEdit,
    pub error: Option<String>,
}

// Bounds of the bundled `map-limon.webp` (rows 135–445 of the stitched z14 tiles).
const LON_WEST: f32 = -83.0786133;
const LON_EAST: f32 = -83.0126953;
const LAT_SOUTH: f32 = 9.97451;
const LAT_NORTH: f32 = 10.00072;

const MAP_RADIUS: f32 = 16.0;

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
    state.location_draft.error = None;
    state.location_modal = false;
    true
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
pub fn map_focus(s: &State) -> (f32, f32) {
    if let (Some(lat), Some(lng)) = (
        parse_coord(&s.merchant.business_draft.lat.text),
        parse_coord(&s.merchant.business_draft.lng.text),
    ) {
        if valid_coords(lat, lng) {
            return (lat, lng);
        }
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

fn lat_lng_from_px(x: f64, y: f64, z: u8) -> (f32, f32) {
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

/// Map card: OSM raster + city pill + business pins + selected-zone pin with a
/// pulsing ring + hairline frame + attribution row.
pub fn map_panel(s: &State, t: &Tokens, _show_businesses: bool) -> El {
    let (focus_lat, focus_lng) = map_focus(s);
    let (view_lat, view_lng) = map_view_center(s);
    let business_draft = map_picking(s);
    let owned_business = s.role == crate::Role::Negocio
        && crate::merchant::owned_business_index(s).is_some_and(|idx| {
            catalog::businesses()
                .get(idx)
                .is_some_and(|b| b.lat != 0.0 || b.lng != 0.0)
        }) || business_draft;
    let focus_is_business = owned_business;
    let user_pin = if owned_business {
        None
    } else if s.location_modal && let Some((lat, lng)) = draft_coords(s) {
        let label = s.location_draft.label.text.trim();
        Some((
            lat,
            lng,
            if label.is_empty() {
                "Ubicación seleccionada".to_string()
            } else {
                label.to_string()
            },
        ))
    } else {
        s.user_location
            .as_ref()
            .map(|location| (location.lat, location.lng, location.label.clone()))
    };
    let focus_name = if owned_business {
        if business_draft {
            let name = s.merchant.business_draft.name.text.trim();
            if name.is_empty() {
                "Ubicación del negocio".to_string()
            } else {
                name.to_string()
            }
        } else {
            crate::merchant::owned_business_index(s)
                .and_then(|idx| catalog::businesses().get(idx))
                .map(|b| b.name.to_string())
                .unwrap_or_else(|| "Negocio".to_string())
        }
    } else {
        user_pin
            .as_ref()
            .map(|(_, _, label)| label.clone())
            .unwrap_or_else(|| "Sin ubicación".to_string())
    };
    let z = if s.role == crate::Role::Negocio {
        s.merchant.map_zoom.clamp(11, 18)
    } else {
        15u8
    };
    let (cx, cy) = focus_px(view_lat, view_lng, z);
    let start_x = cx - 768.0 / 2.0;
    let start_y = cy - 310.0 / 2.0;
    let min_x = start_x.div_euclid(256.0) as i32;
    let max_x = (start_x + 768.0).div_euclid(256.0) as i32;
    let min_y = start_y.div_euclid(256.0) as i32;
    let max_y = (start_y + 310.0).div_euclid(256.0) as i32;
    let tile_mode = s.photos.as_ref().is_some_and(|photos| photos.has_tiles());
    let project = |lat: f32, lng: f32| -> (f32, f32) {
        let (wx, wy) = focus_px(lat, lng, z);
        (
            ((wx - start_x) / 768.0) as f32,
            ((wy - start_y) / 310.0) as f32,
        )
    };

    let mut map = el()
        .key("osm-map")
        .w_full()
        .aspect_ratio(768.0 / 310.0)
        .radius(MAP_RADIUS)
        .clip_rounded(MAP_RADIUS)
        .fill(t.control_strong);

    if tile_mode {
        if let Some(photos) = s.photos.as_ref() {
            for ty in min_y..=max_y {
                for tx in min_x..=max_x {
                    if tx < 0 || ty < 0 || tx >= (1 << z) || ty >= (1 << z) {
                        continue;
                    }
                    if let Some(tile) = photos.tile(z, tx as u32, ty as u32) {
                        let fx = ((tx as f64 * 256.0 - start_x) / 768.0) as f32;
                        let fy = ((ty as f64 * 256.0 - start_y) / 310.0) as f32;
                        map = map.child(
                            el().key(format!("map-tile-{tx}-{ty}"))
                                .inert()
                                .absolute_frac(fx, fy)
                                .w_frac(256.0 / 768.0)
                                .h_frac(256.0 / 310.0)
                                .child(
                                    el().key("map-tile-img")
                                        .w_full()
                                        .h_full()
                                        .pixels_fit(tile.pixels(), SurfaceFit::Fill),
                                ),
                        );
                    }
                }
            }
        }
    } else {
        map = map.child(match s.photos.as_ref() {
            Some(photos) => el()
                .key("map-img")
                .inert()
                .w_full()
                .h_full()
                .pixels_fit(photos.map().pixels(), SurfaceFit::Fill),
            None => el().key("map-img").inert().w_full().h_full(),
        });
    }

    let pin_point = if focus_is_business {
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
        .child(
            text(if focus_is_business {
                if map_picking(s) {
                    "Toca el mapa para fijar tu negocio"
                } else {
                    "Ubicación real"
                }
            } else if user_pin.is_some() {
                "Ubicación"
            } else {
                "Sin ubicación"
            })
            .font(theme::CHIP_SUB)
            .color(t.text),
        );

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
            text("© OpenStreetMap contributors")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        )
        .child(
            text(focus_name)
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );

    let map = map
        .child(city_pill)
        .child(frame)
        .touch_drags_at_once()
        .on_wheel(
            |state: &mut State, e: rune::WheelEvent, _tx: &mut rune::Tx| -> bool {
                if state.role != crate::Role::Negocio || !(e.mods.ctrl || e.mods.cmd) {
                    return false;
                }
                if e.dy < 0.0 {
                    state.merchant.map_zoom = (state.merchant.map_zoom + 1).min(18);
                } else if e.dy > 0.0 {
                    state.merchant.map_zoom = state.merchant.map_zoom.saturating_sub(1).max(11);
                } else {
                    return false;
                }
                crate::cloud::ensure_map(state);
                true
            },
        )
        .on_drag(
        |state: &mut State, d: &mut rune::Drag, _tx: &mut rune::Tx| {
            if state.role != crate::Role::Negocio {
                return;
            }
            let z = state.merchant.map_zoom.clamp(11, 18);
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
                    if moved < 6.0 {
                        if map_picking(state) && d.w > 0.0 && d.h > 0.0 {
                            let (view_lat, view_lng) = map_view_center(state);
                            let (cx, cy) = focus_px(view_lat, view_lng, z);
                            let wx = cx + ((d.x / d.w) as f64 - 0.5) * 768.0;
                            let wy = cy + ((d.y / d.h) as f64 - 0.5) * 310.0;
                            let (lat, lng) = lat_lng_from_px(wx, wy, z);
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
                            state.merchant.business_draft.error = None;
                            state.merchant.map_center = Some((view_lat, view_lng));
                        }
                    }
                    state.merchant.map_pan = (0.0, 0.0);
                    state.merchant.map_drag_start = None;
                    crate::cloud::ensure_map(state);
                }
            }
        },
    );

    let controls = if s.role == crate::Role::Negocio {
        Some(
            col()
                .key("map-zoom-controls")
                .absolute_frac(0.94, 0.12)
                .gap(6.0)
                .child(interactive(
                    row()
                        .key("map-zoom-in")
                        .role("button")
                        .label("Acercar mapa")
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
                        .on_press(|state: &mut State| {
                            state.merchant.map_zoom =
                                (state.merchant.map_zoom + 1).min(18);
                            crate::cloud::ensure_map(state);
                        })
                        .child(text("+").font(theme::NUMERIC).color(t.text)),
                ))
                .child(interactive(
                    row()
                        .key("map-zoom-out")
                        .role("button")
                        .label("Alejar mapa")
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
                        .on_press(|state: &mut State| {
                            state.merchant.map_zoom =
                                state.merchant.map_zoom.saturating_sub(1).max(11);
                            crate::cloud::ensure_map(state);
                        })
                        .child(text("−").font(theme::NUMERIC).color(t.text)),
                )),
        )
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
                .focus_ring(2.0, 2.0, t.accent)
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
            .focus_ring(2.0, 2.0, t.accent)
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
                .child(
                    text("Los negocios se ordenan por distancia a tu ubicación.")
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        )
}

/// User-input location modal: map, address/place, lat/lng, geocode helper and
/// Cancelar / Usar esta ubicación footer. No hardcoded zones.
pub fn location_modal(s: &State, t: &Tokens) -> El {
    let header = row()
        .key("location-header")
        .w_full()
        .h(60.0)
        .px(18.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .gap(2.0)
                .child(text("UBICACIÓN").font(theme::EYEBROW).color(t.accent_text))
                .child(
                    text("¿Dónde estás?")
                        .font(theme::SECTION_TITLE)
                        .color(t.text),
                ),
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
                        .focus_within_ring(1.5, 0.0, t.accent)
                        .px(13.0)
                        .py(4.0)
                        .child(location_input(
                            "location-label",
                            "Dirección o lugar",
                            "Ej. 200 m norte de la iglesia…",
                            &s.location_draft.label,
                            t,
                            |state| Some(&mut state.location_draft.label),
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
                                .focus_within_ring(1.5, 0.0, t.accent)
                                .px(13.0)
                                .py(4.0)
                                .child(location_input(
                                    "location-lat",
                                    "Latitud",
                                    "9.990700",
                                    &s.location_draft.lat,
                                    t,
                                    |state| Some(&mut state.location_draft.lat),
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
                                .focus_within_ring(1.5, 0.0, t.accent)
                                .px(13.0)
                                .py(4.0)
                                .child(location_input(
                                    "location-lng",
                                    "Longitud",
                                    "-83.035900",
                                    &s.location_draft.lng,
                                    t,
                                    |state| Some(&mut state.location_draft.lng),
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
                        .focus_ring(2.0, 2.0, t.accent)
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
                        .focus_ring(2.0, 2.0, t.accent)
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
                    text("Pide permiso al sistema para usar la ubicación del dispositivo, o escribe una dirección / latitud y longitud.")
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
                .child(map_panel(s, t, true))
                .child(form),
        );

    let cancel = interactive(
        row()
            .key("location-cancel")
            .role("button")
            .label("Cancelar")
            .focusable(true)
            .focus_ring(2.0, 2.0, t.accent)
            .press_on_return()
            .h(44.0)
            .px(18.0)
            .radius(22.0)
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
            .focus_ring(2.0, 2.0, t.accent)
            .press_on_return()
            .default_button()
            .h(44.0)
            .px(20.0)
            .radius(22.0)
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
        .h(680.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .modal_tx(true, |state: &mut State, _tx| state.location_modal = false)
        .child(header)
        .child(body)
        .child(footer);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_fractions_stay_inside_visible_margin() {
        let center = map_bounds_center();
        let points = std::iter::once(map_frac(center.0, center.1)).chain(
            catalog::businesses()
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
}
