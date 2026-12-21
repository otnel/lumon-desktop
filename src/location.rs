//! Map-based location selection — Limón, Costa Rica.
//!
//! The stitched OpenStreetMap raster (z14 tiles, 768×512, aspect 3:2) covers a
//! known lon/lat box; geographic points are projected to fractional positions
//! inside that box and drawn as absolutely-positioned pins over the image.

use rune::{El, SurfaceFit, col, el, icon, row, text};

use crate::catalog;
use crate::icons::{MAP_PIN_ICON, X_ICON};
use crate::theme::{self, Tokens};
use crate::view::interactive;
use crate::State;

pub struct Zone {
    pub name: &'static str,
    pub lat: f32,
    pub lng: f32,
}

pub const ZONES: &[Zone] = &[
    Zone { name: "Centro de Limón", lat: 9.9907, lng: -83.0359 },
    Zone { name: "Limoncito", lat: 9.9770, lng: -83.0407 },
    Zone { name: "Barrio Quinto", lat: 9.9978, lng: -83.0480 },
];

// Bounds of the bundled `map-limon.webp` stitched z14 tiles.
const LON_WEST: f32 = -83.0786133;
const LON_EAST: f32 = -83.0126953;
const LAT_SOUTH: f32 = 9.96885;
const LAT_NORTH: f32 = 10.01213;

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
fn map_frac(lat: f32, lng: f32) -> (f32, f32) {
    let x = (lng - LON_WEST) / (LON_EAST - LON_WEST);
    let y = (LAT_NORTH - lat) / (LAT_NORTH - LAT_SOUTH);
    (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
}

fn zone_index(s: &State) -> usize {
    s.zone.min(ZONES.len() - 1)
}

/// Map card: OSM raster + business pins + selected-zone pin + caption row.
pub fn map_panel(s: &State, t: &Tokens, show_businesses: bool) -> El {
    let mut map = el()
        .key("osm-map")
        .w_full()
        .h(200.0)
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(t.control_strong);

    map = map.child(match s.photos.as_ref() {
        Some(photos) => el()
            .key("map-img")
            .w_full()
            .h_full()
            .pixels_fit(photos.map().pixels(), SurfaceFit::Fill),
        None => el().key("map-img").w_full().h_full(),
    });

    if show_businesses {
        for (i, business) in catalog::BUSINESSES.iter().enumerate() {
            let (x, y) = map_frac(business.lat, business.lng);
            map = map.child(
                el().key(format!("biz-pin-{i}"))
                    .absolute_frac(x - 0.006, y - 0.006)
                    .size(10.0, 10.0)
                    .radius(5.0)
                    .fill(t.accent)
                    .border(1.0, t.panel),
            );
        }
    }

    let zone = &ZONES[zone_index(s)];
    let (zx, zy) = map_frac(zone.lat, zone.lng);
    map = map.child(
        el().key("zone-pin")
            .absolute_frac(zx - 0.011, zy - 0.011)
            .size(18.0, 18.0)
            .radius(9.0)
            .fill(t.text)
            .border(2.0, t.accent),
    );

    let caption = row()
        .key("map-caption")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text("Mapa © OpenStreetMap contributors")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        )
        .child(
            text(format!("Zona: {}", zone.name))
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );

    col()
        .key("map-panel")
        .w_full()
        .gap(4.0)
        .child(map)
        .child(caption)
}

/// Zone selector pills.
pub fn zones_row(s: &State, t: &Tokens) -> El {
    let selected = zone_index(s);
    let mut pills = row().key("zone-pills").w_full().flex_wrap().gap(8.0);
    for (idx, zone) in ZONES.iter().enumerate() {
        let active = selected == idx;
        let fg = if active { t.on_accent } else { t.text };
        pills = pills.child(interactive(
            row().key(format!("zone-{idx}"))
                .role("button")
                .label(zone.name)
                .checked(active)
                .focusable(true)
                .h(36.0)
                .px(14.0)
                .gap(6.0)
                .radius(18.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.zone = idx)
                .child(icon(&MAP_PIN_ICON, 14.0).color(fg))
                .child(text(zone.name).font(theme::TAB_LABEL).color(fg)),
        ));
    }
    pills
}

fn close_button(t: &Tokens) -> El {
    interactive(
        el().key("location-close")
            .role("button")
            .label("Cerrar")
            .focusable(true)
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

/// Location picker modal: map + zone pills + apply.
pub fn location_modal(s: &State, t: &Tokens) -> El {
    let header = row()
        .key("location-header")
        .w_full()
        .h(58.0)
        .px(18.0)
        .center_y()
        .justify_between()
        .child(
            col().gap(1.0)
                .child(text("UBICACIÓN").font(theme::EYEBROW).color(t.accent_text))
                .child(
                    text("¿Dónde lo quieres?")
                        .font(theme::SECTION_TITLE)
                        .color(t.text),
                ),
        )
        .child(close_button(t));

    let body = col()
        .key("location-body")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .px(18.0)
        .gap(10.0)
        .child(
            text("Elige tu zona de entrega en Limón")
                .font(theme::BODY)
                .color(t.text_secondary),
        )
        .child(map_panel(s, t, true))
        .child(zones_row(s, t));

    let apply = interactive(
        row().key("location-apply")
            .role("button")
            .label("Usar esta ubicación")
            .focusable(true)
            .h(44.0)
            .px(20.0)
            .radius(22.0)
            .center_y()
            .fill(t.accent)
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| state.location_modal = false)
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
        .justify_end()
        .child(apply);

    let dialog = col()
        .key("location-dialog")
        .w(600.0)
        .h(520.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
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
        .on_background_press(|state: &mut State| state.location_modal = false)
        .on_escape(|state: &mut State, _tx| state.location_modal = false)
        .child(dialog)
}
