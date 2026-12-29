//! Cliente Inicio - full-bleed business map home.
//!
//! The default Cliente landing view is an interactive tile map centered on the
//! user's saved location (`location=` preference). Every catalog business with
//! real coordinates is plotted at its own registered point (no invented or
//! fanned-out positions; a business without coordinates is not plotted until
//! the API provides them). A minimal floating card lists the businesses
//! sorted by distance from the saved location; clicking a business (in the card
//! or on the map) shows its products inside the card, and clicking a product
//! opens the shared product window. The classic catalog feed stays available
//! through the `home-view-toggle` ("Mapa" / "Catálogo").

use rune::{El, Icon, ScrollSpec, col, el, icon, row, text};

use crate::catalog::{self, Business};
use crate::icons::{
    CHEVRON_DOWN_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON, GRID_ICON, LOCATE_ICON,
    MAP_PIN_ICON, MINUS_ICON, PLUS_ICON, STORE_ICON,
};
use crate::index;
use crate::location;
use crate::map_tiles::TileView;
use crate::theme::{self, Tokens};
use crate::view::interactive;
use crate::{Role, State};

pub(crate) const DEFAULT_ZOOM: u8 = 13;
const MIN_ZOOM: u8 = 9;
const MAP_PANEL_RADIUS: f32 = 22.0;
const CARD_RADIUS: f32 = 20.0;
const GRID_W: f32 = 768.0;
const GRID_H: f32 = 310.0;

/// True while the Cliente panel should render the full-bleed map home.
pub(crate) fn is_map_home(s: &State) -> bool {
    s.role == Role::Cliente
        && s.selected == 0
        && s.business_view.is_none()
        && !s.home_catalog
}

/// Map viewport center: the user's saved location (or the session pan) - this
/// is the persisted area the user entered.
pub(crate) fn view_center(s: &State) -> (f32, f32) {
    s.home_map_center.unwrap_or_else(|| {
        location::user_point(s).unwrap_or_else(location::map_bounds_center)
    })
}

/// Logical display zoom for the map home, clamped to the active basemap.
pub(crate) fn view_zoom(s: &State) -> u8 {
    s.home_map_zoom
        .clamp(MIN_ZOOM, s.map_layer.max_display_zoom())
}

/// Shared "Mapa" / "Catálogo" segmented switch rendered inside the map home
/// overlay and in the catalog feed header.
pub(crate) fn view_toggle(s: &State, t: &Tokens) -> El {
    row()
        .key("home-view-toggle")
        .h(40.0)
        .padding(3.0)
        .gap(2.0)
        .radius(12.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(view_toggle_segment(
            "home-view-map",
            "Mapa",
            &MAP_PIN_ICON,
            !s.home_catalog,
            false,
            t,
        ))
        .child(view_toggle_segment(
            "home-view-catalog",
            "Catálogo",
            &GRID_ICON,
            s.home_catalog,
            true,
            t,
        ))
}

/// Compact "Mapa" return button used in the catalog feed header (the map view
/// itself carries the full Mapa / Catálogo segmented toggle).
pub(crate) fn catalog_map_button(t: &Tokens) -> El {
    interactive(
        row()
            .key("home-view-map")
            .role("button")
            .label("Abrir vista de mapa")
            .help("Cambiar a la vista de mapa")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 1.0, t.focus)
            .h(40.0)
            .px(12.0)
            .gap(7.0)
            .radius(12.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| state.home_catalog = false)
            .child(icon(&MAP_PIN_ICON, 14.0).color(t.text))
            .child(text("Mapa").font(theme::TAB_LABEL).color(t.text)),
    )
}

fn view_toggle_segment(
    key: &'static str,
    label: &'static str,
    glyph: &'static Icon,
    active: bool,
    catalog: bool,
    t: &Tokens,
) -> El {
    interactive(
        row()
            .key(key)
            .role("tab")
            .label(label)
            .checked(active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 1.0, t.focus)
            .h(34.0)
            .px(10.0)
            .gap(6.0)
            .radius(9.0)
            .center_y()
            .fill(if active { t.accent_soft } else { t.control })
            .border(1.0, if active { t.accent_border } else { t.control })
            .border_layout()
            .hover(t.hover)
            .hover_fill(if active {
                t.accent_wash
            } else {
                t.control_strong
            })
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.home_catalog = catalog;
            })
            .child(icon(glyph, 14.0).color(if active {
                t.accent_text
            } else {
                t.text_secondary
            }))
            .child(text(label).font(theme::TAB_LABEL).color(if active {
                t.accent_text
            } else {
                t.text_secondary
            })),
    )
}

/// Full-bleed tile map with the floating minimal business card.
pub fn panel(s: &State, t: &Tokens, width: f32, height: f32) -> El {
    let (center_lat, center_lng) = view_center(s);
    let zoom = view_zoom(s);
    let view = TileView::centered(center_lat, center_lng, zoom);
    let scale = (width / GRID_W).max(height / GRID_H).max(0.01);
    let map_w = GRID_W * scale;
    let map_h = GRID_H * scale;
    let off_x = (width - map_w) * 0.5;
    let off_y = (height - map_h) * 0.5;

    let map_base = el()
        .key("home-map-canvas")
        .absolute(off_x, off_y)
        .w(map_w)
        .h(map_h)
        .fill(t.control_strong);
    let mut map_layer = view.layer(map_base, s, "home-map", "home-map-fallback");

    let businesses = catalog::businesses();
    let located = located_businesses();

    // Saved-location marker (shared location pin style).
    if let Some(location) = &s.user_location {
        let (fx, fy) = view.project(location.lat, location.lng);
        let sx = off_x + fx * map_w;
        let sy = off_y + fy * map_h;
        if (-16.0..=width + 16.0).contains(&sx) && (-16.0..=height + 16.0).contains(&sy) {
            let label = format!("Ubicación del usuario · {}", location.label);
            map_layer = map_layer.child(
                el().key("home-map-user-pin")
                    .inert()
                    .role("img")
                    .label(label.clone())
                    .help(label)
                    .absolute_frac(fx, fy)
                    .offset(-11.0, -11.0)
                    .size(22.0, 22.0)
                    .radius(11.0)
                    .center()
                    .fill(t.panel)
                    .border(2.0, t.accent)
                    .border_layout()
                    .child(el().size(8.0, 8.0).radius(4.0).fill(t.accent)),
            );
        }
    }

    let mut regular_markers: Vec<El> = Vec::new();
    let mut selected_markers: Vec<El> = Vec::new();
    for &idx in &located {
        let Some(business) = businesses.get(idx) else {
            continue;
        };
        let selected = s.home_map_business == Some(idx);
        // Exact registered coordinates: the marker is anchored at the
        // business's real point, never displaced around a placeholder.
        let (fx, fy) = view.project(business.lat, business.lng);
        let sx = off_x + fx * map_w;
        let sy = off_y + fy * map_h;
        if sx < -36.0 || sx > width + 36.0 || sy < -36.0 || sy > height + 36.0 {
            continue;
        }
        let style = business_marker_style(selected, t);
        let hit = style.size + 4.0;
        let name = business.name.clone();
        let meta = business_meta(s, idx, business);
        let label = format!("Ver productos de {name}");
        let node = interactive(
            el().key(format!("home-map-marker-{idx}"))
                .role("button")
                .label(label)
                .help(format!("{name} · {meta}"))
                .checked(selected)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .absolute_frac(fx, fy)
                .offset(-hit / 2.0, -hit / 2.0)
                .size(hit, hit)
                .radius(hit / 2.0)
                .center()
                .on_press(move |state: &mut State| open_business(state, idx))
                .child(
                    el().size(style.size, style.size)
                        .radius(style.size / 2.0)
                        .continuous_corners()
                        .center()
                        .fill(style.fill)
                        .border(style.border_w, style.border)
                        .border_layout()
                        .hover_fill(t.accent_hover)
                        .shadow(3.0, 8.0, theme::shadow(t).alpha(0.55))
                        .child(
                            icon(&STORE_ICON, style.icon_size)
                                .color(style.foreground),
                        ),
                ),
        );
        if selected {
            selected_markers.push(node);
        } else {
            regular_markers.push(node);
        }
    }
    for marker in regular_markers.into_iter().chain(selected_markers) {
        map_layer = map_layer.child(marker);
    }

    // A business is "visible" when its marker can be seen on the uncovered map
    // area; otherwise the card offers "Ver todos" to fit the business bounds.
    let any_visible = located.iter().any(|&idx| {
        let b = &businesses[idx];
        let (fx, fy) = view.project(b.lat, b.lng);
        let sx = off_x + fx * map_w;
        let sy = off_y + fy * map_h;
        let card_w = (width * 0.36).clamp(292.0, 360.0);
        sx > card_w + 44.0 && sx < width - 24.0 && sy > 64.0 && sy < height - 56.0
    });

    let card_w = (width * 0.36).clamp(292.0, 360.0);
    let card_h = (height - 70.0 - 56.0).clamp(220.0, 520.0);
    let compact_legend = width < 660.0;
    let card_or_pill = if s.home_map_card_open {
        card(s, t, card_w, card_h, !any_visible)
    } else {
        collapsed_card(s, t)
    };

    let map_stage = col()
        .key("home-map-stage")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.control_strong)
        .touch_drags_at_once()
        .on_wheel(home_map_wheel)
        .on_drag(home_map_drag)
        .child(map_layer);

    let location_pill = location_pill(s, t);
    let mut root = col()
        .key("home-map")
        .grow(1.0)
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .radius(MAP_PANEL_RADIUS)
        .continuous_corners()
        .clip_rounded(MAP_PANEL_RADIUS)
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(8.0, 24.0, theme::shadow(t).alpha(0.55))
        .child(map_stage)
        .child(view_toggle(s, t).absolute(16.0, 16.0))
        .child(location_pill)
        .child(card_or_pill)
        .child(zoom_controls(t))
        .child(attribution(s, t))
        .child(legend(s, t, compact_legend));

    if location::user_point(s).is_some() {
        root = root.child(
            interactive(
                el().key("home-map-locate")
                    .role("button")
                    .label("Centrar en mi ubicación")
                    .help("Centrar el mapa en tu ubicación guardada")
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .pin(None, Some(66.0), Some(16.0), None)
                    .size(36.0, 36.0)
                    .radius(18.0)
                    .continuous_corners()
                    .center()
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .shadow(4.0, 12.0, theme::shadow(t).alpha(0.45))
                    .hover(t.hover)
                    .hover_fill(t.control_strong)
                    .press(t.press)
                    .on_press(|state: &mut State| {
                        state.home_map_center = None;
                        state.home_map_zoom = DEFAULT_ZOOM;
                        state.home_map_drag_start = None;
                        crate::cloud::ensure_map(state);
                    })
                    .child(icon(&LOCATE_ICON, 15.0).color(t.text)),
            ),
        );
    }
    root
}

#[derive(Clone, Copy)]
struct BusinessMarkerStyle {
    size: f32,
    icon_size: f32,
    fill: rune::Color,
    border: rune::Color,
    border_w: f32,
    foreground: rune::Color,
}

/// One shared descriptor for business map markers: every marker is the
/// documented accent-filled map-marker exception; the selected business is
/// larger with a stronger rim and paints last.
fn business_marker_style(selected: bool, t: &Tokens) -> BusinessMarkerStyle {
    if selected {
        BusinessMarkerStyle {
            size: 38.0,
            icon_size: 18.0,
            fill: t.accent,
            border: t.panel,
            border_w: 3.0,
            foreground: t.on_accent,
        }
    } else {
        BusinessMarkerStyle {
            size: 30.0,
            icon_size: 15.0,
            fill: t.accent,
            border: t.panel,
            border_w: 2.0,
            foreground: t.on_accent,
        }
    }
}

fn located_businesses() -> Vec<usize> {
    catalog::businesses()
        .iter()
        .enumerate()
        .filter(|(_, b)| location::valid_coords(b.lat, b.lng))
        .map(|(idx, _)| idx)
        .collect()
}

fn sorted_businesses(s: &State, mut items: Vec<usize>) -> Vec<usize> {
    let origin = location::user_point(s);
    let businesses = catalog::businesses();
    items.sort_by(|&a, &b| {
        let da = index::business_distance(origin, a);
        let db = index::business_distance(origin, b);
        da.total_cmp(&db)
            .then_with(|| {
                let closed_a = businesses[a].is_open == Some(false);
                let closed_b = businesses[b].is_open == Some(false);
                closed_a.cmp(&closed_b)
            })
            .then_with(|| {
                businesses[a]
                    .name
                    .to_lowercase()
                    .cmp(&businesses[b].name.to_lowercase())
            })
    });
    items
}

fn business_meta(s: &State, idx: usize, b: &Business) -> String {
    let km = index::business_distance(location::user_point(s), idx);
    let place = if km.is_finite() {
        format!("{km:.1} km").replace('.', ",")
    } else if !b.city.trim().is_empty() {
        b.city.clone()
    } else {
        "Sin ubicación".to_string()
    };
    let category = if b.category.trim().is_empty() {
        "Negocio"
    } else {
        b.category.trim()
    };
    let status = b
        .availability_label()
        .map(|label| format!(" · {label}"))
        .unwrap_or_default();
    format!("{category} · {place}{status}")
}

fn format_count(n: usize) -> String {
    match n {
        1 => "1 negocio".to_string(),
        n => format!("{n} negocios"),
    }
}

/// Opens a business's products inside the card; recenters the map when its
/// marker is outside the comfortable visible area.
fn open_business(state: &mut State, idx: usize) {
    let businesses = catalog::businesses();
    let Some(business) = businesses.get(idx) else {
        return;
    };
    state.home_map_business = Some(idx);
    let lat = business.lat;
    let lng = business.lng;
    if !location::valid_coords(lat, lng) {
        return;
    }
    let (center_lat, center_lng) = view_center(state);
    let view = TileView::centered(center_lat, center_lng, view_zoom(state));
    let (fx, fy) = view.project(lat, lng);
    if !(0.2..=0.8).contains(&fx) || !(0.08..=0.92).contains(&fy) {
        state.home_map_center = Some((lat, lng));
        state.home_map_drag_start = None;
        crate::cloud::ensure_map(state);
    }
}

/// Fits the map around every located business (useful when the saved area has
/// no businesses nearby).
fn show_all_businesses(state: &mut State) {
    let located = located_businesses();
    if located.is_empty() {
        return;
    }
    let businesses = catalog::businesses();
    let mut min_lat = f32::MAX;
    let mut max_lat = f32::MIN;
    let mut min_lng = f32::MAX;
    let mut max_lng = f32::MIN;
    for idx in located {
        let Some(b) = businesses.get(idx) else {
            continue;
        };
        min_lat = min_lat.min(b.lat);
        max_lat = max_lat.max(b.lat);
        min_lng = min_lng.min(b.lng);
        max_lng = max_lng.max(b.lng);
    }
    if !(min_lat <= max_lat) {
        return;
    }
    let center = ((min_lat + max_lat) * 0.5, (min_lng + max_lng) * 0.5);
    let span = (max_lat - min_lat).max(max_lng - min_lng);
    let zoom = if span <= 0.03 {
        DEFAULT_ZOOM
    } else if span <= 0.08 {
        13
    } else if span <= 0.18 {
        12
    } else if span <= 0.4 {
        11
    } else if span <= 0.9 {
        10
    } else {
        MIN_ZOOM
    };
    let max_z = state.map_layer.max_display_zoom();
    state.home_map_center = Some(center);
    state.home_map_zoom = zoom.clamp(MIN_ZOOM, max_z);
    state.home_map_drag_start = None;
    crate::cloud::ensure_map(state);
}

fn zoom_in(state: &mut State) {
    let next = (view_zoom(state) + 1).min(state.map_layer.max_display_zoom());
    state.home_map_zoom = next;
    crate::cloud::ensure_map(state);
}

fn zoom_out(state: &mut State) {
    let next = view_zoom(state).saturating_sub(1).max(MIN_ZOOM);
    state.home_map_zoom = next;
    crate::cloud::ensure_map(state);
}

fn home_map_wheel(state: &mut State, e: rune::WheelEvent, _tx: &mut rune::Tx) -> bool {
    if e.dy == 0.0 {
        return false;
    }
    let current = view_zoom(state);
    let max_z = state.map_layer.max_display_zoom();
    let next = if e.dy < 0.0 {
        (current + 1).min(max_z)
    } else {
        current.saturating_sub(1).max(MIN_ZOOM)
    };
    if next != current {
        state.home_map_zoom = next;
        crate::cloud::ensure_map(state);
    }
    true
}

fn home_map_drag(state: &mut State, d: &mut rune::Drag, _tx: &mut rune::Tx) {
    match d.phase {
        rune::Phase::Down => {
            state.home_map_drag_start = Some(view_center(state));
        }
        rune::Phase::Move => {
            let Some((start_lat, start_lng)) = state.home_map_drag_start else {
                return;
            };
            if d.w <= 0.0 || d.h <= 0.0 || (d.dx == 0.0 && d.dy == 0.0) {
                return;
            }
            let scale = (d.w / GRID_W).max(d.h / GRID_H).max(0.01);
            let map_w = GRID_W * scale;
            let map_h = GRID_H * scale;
            let view = TileView::centered(start_lat, start_lng, view_zoom(state));
            let (lat, lng) = view.panned_center(
                start_lat,
                start_lng,
                d.dx / map_w,
                d.dy / map_h,
            );
            let (cur_lat, cur_lng) = view_center(state);
            if (lat - cur_lat).abs() > f32::EPSILON || (lng - cur_lng).abs() > f32::EPSILON {
                state.home_map_center = Some((lat, lng));
                crate::cloud::ensure_map(state);
            }
        }
        rune::Phase::Up => {
            if d.cancelled()
                && let Some((lat, lng)) = state.home_map_drag_start
            {
                state.home_map_center = Some((lat, lng));
                crate::cloud::ensure_map(state);
            }
            state.home_map_drag_start = None;
        }
    }
}

fn location_pill(s: &State, t: &Tokens) -> El {
    let label = location::user_label(s);
    let label_for_help = label.clone();
    interactive(
        row()
            .key("home-map-location")
            .role("button")
            .label(format!("Cambiar ubicación, actual: {label}"))
            .help(format!("Cambiar ubicación, actual: {label_for_help}"))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .pin(None, Some(16.0), Some(16.0), None)
            .h(40.0)
            .px(10.0)
            .gap(8.0)
            .radius(12.0)
            .center_y()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .shadow(4.0, 12.0, theme::shadow(t).alpha(0.45))
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| location::open_modal(state))
            .child(
                el().size(28.0, 28.0)
                    .radius(14.0)
                    .center()
                    .fill(t.control_strong)
                    .child(icon(&MAP_PIN_ICON, 14.0).color(t.text)),
            )
            .child(
                col()
                    .gap(0.0)
                    .child(text("Ubicación").font(theme::CHIP_SUB).color(t.text_secondary))
                    .child(
                        text(label.clone())
                            .font(theme::CHIP_TITLE)
                            .color(t.text)
                            .max_w(175.0)
                            .truncate()
                            .help_when_truncated(label),
                    ),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 13.0).color(t.text_secondary)),
    )
}

fn zoom_controls(t: &Tokens) -> El {
    col()
        .key("home-map-zoom-controls")
        .pin(None, None, Some(16.0), Some(54.0))
        .gap(6.0)
        .child(zoom_button(
            "home-map-zoom-in",
            "Acercar mapa",
            &PLUS_ICON,
            t,
            zoom_in,
        ))
        .child(zoom_button(
            "home-map-zoom-out",
            "Alejar mapa",
            &MINUS_ICON,
            t,
            zoom_out,
        ))
}

fn zoom_button(
    key: &'static str,
    label: &'static str,
    glyph: &'static Icon,
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    interactive(
        el().key(key)
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .size(36.0, 36.0)
            .radius(18.0)
            .continuous_corners()
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .shadow(4.0, 12.0, theme::shadow(t).alpha(0.45))
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(move |state: &mut State| on_press(state))
            .child(icon(glyph, 15.0).color(t.text)),
    )
}

fn attribution(s: &State, t: &Tokens) -> El {
    row()
        .key("home-map-attribution")
        .inert()
        .pin(Some(16.0), None, None, Some(14.0))
        .h(26.0)
        .px(10.0)
        .center_y()
        .radius(13.0)
        .continuous_corners()
        .fill(t.panel.alpha(0.94))
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text(s.map_layer.attribution())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        )
}

fn legend(s: &State, t: &Tokens, compact: bool) -> El {
    let business_swatch = el()
        .size(10.0, 10.0)
        .radius(5.0)
        .fill(t.accent)
        .border(1.5, t.panel)
        .border_layout();
    let user_swatch = el()
        .size(10.0, 10.0)
        .radius(5.0)
        .center()
        .fill(t.panel)
        .border(1.5, t.accent)
        .border_layout()
        .child(el().size(4.0, 4.0).radius(2.0).fill(t.accent));
    let mut legend = row()
        .key("home-map-legend")
        .inert()
        .role("img")
        .label("Leyenda del mapa: Negocios y tu ubicación")
        .pin(None, None, Some(16.0), Some(14.0))
        .h(26.0)
        .px(if compact { 8.0 } else { 10.0 })
        .gap(if compact { 6.0 } else { 10.0 })
        .center_y()
        .radius(13.0)
        .continuous_corners()
        .fill(t.panel.alpha(0.94))
        .border(1.0, t.panel_border)
        .border_layout();
    if compact {
        legend = legend.child(business_swatch);
        if location::user_point(s).is_some() {
            legend = legend.child(user_swatch);
        }
    } else {
        let mut business = row().center_y().gap(5.0).child(business_swatch);
        if location::user_point(s).is_some() {
            business = business.child(
                text("Negocios")
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            );
        }
        legend = legend.child(business);
        if location::user_point(s).is_some() {
            legend = legend.child(
                row()
                    .center_y()
                    .gap(5.0)
                    .child(user_swatch)
                    .child(
                        text("Tu ubicación")
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            );
        }
    }
    legend
}

fn card_minimize_button(t: &Tokens) -> El {
    interactive(
        el().key("home-map-card-toggle")
            .role("button")
            .label("Minimizar tarjeta de negocios")
            .help("Minimizar la tarjeta y dejar el mapa libre")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 1.0, t.focus)
            .size(28.0, 28.0)
            .radius(14.0)
            .continuous_corners()
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| state.home_map_card_open = false)
            .child(icon(&MINUS_ICON, 13.0).color(t.text_secondary)),
    )
}

/// Compact pill shown when the business card is minimized; restores it.
fn collapsed_card(s: &State, t: &Tokens) -> El {
    let count = located_businesses().len();
    interactive(
        row()
            .key("home-map-card-toggle")
            .role("button")
            .label("Abrir tarjeta de negocios")
            .help("Mostrar la tarjeta de negocios y productos")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .absolute(16.0, 70.0)
            .h(40.0)
            .px(12.0)
            .gap(8.0)
            .radius(14.0)
            .center_y()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .shadow(6.0, 16.0, theme::shadow(t).alpha(0.5))
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| state.home_map_card_open = true)
            .child(icon(&STORE_ICON, 15.0).color(t.accent_text))
            .child(text("Negocios").font(theme::TAB_LABEL).color(t.text))
            .child(
                text(format_count(count))
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            )
            .child(icon(&CHEVRON_RIGHT_ICON, 13.0).color(t.text_secondary)),
    )
}

fn card(s: &State, t: &Tokens, card_w: f32, card_h: f32, show_fit: bool) -> El {
    let businesses = catalog::businesses();
    let detail = s
        .home_map_business
        .filter(|&idx| businesses.get(idx).is_some());
    let body = match detail {
        Some(idx) => business_detail(s, t, idx),
        None => business_list(s, t, show_fit),
    };
    col()
        .key("home-map-card")
        .absolute(16.0, 70.0)
        .w(card_w)
        .h(card_h)
        .radius(CARD_RADIUS)
        .continuous_corners()
        .clip_rounded(CARD_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(10.0, 28.0, theme::shadow(t).alpha(0.55))
        .child(body)
}

fn business_list(s: &State, t: &Tokens, show_fit: bool) -> El {
    let located = located_businesses();
    let listed = sorted_businesses(s, located);
    let label = location::user_label(s);
    let label_help = label.clone();

    let mut head_actions = row().center_y().gap(6.0);
    if show_fit && !listed.is_empty() {
        head_actions = head_actions.child(
            interactive(
                row()
                    .key("home-map-fit")
                    .role("button")
                    .label("Ver todos los negocios en el mapa")
                    .help("Centrar el mapa en todos los negocios")
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 1.0, t.focus)
                    .h(26.0)
                    .px(9.0)
                    .radius(13.0)
                    .center_y()
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .hover_fill(t.control_strong)
                    .press(t.press)
                    .on_press(|state: &mut State| show_all_businesses(state))
                    .child(text("Ver todos").font(theme::CHIP_SUB).color(t.accent_text)),
            ),
        );
    }
    head_actions = head_actions.child(
        text(format_count(listed.len()))
            .font(theme::CAPTION)
            .color(t.text_secondary),
    );
    head_actions = head_actions.child(card_minimize_button(t));

    let header = col()
        .key("home-map-list-header")
        .w_full()
        .px(14.0)
        .pt(13.0)
        .pb(9.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text("Negocios")
                        .font(theme::PANEL_TITLE)
                        .color(t.text),
                )
                .child(head_actions),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(5.0)
                .child(icon(&MAP_PIN_ICON, 12.0).color(t.text_secondary))
                .child(
                    text(label.clone())
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(label_help),
                ),
        );

    let body: El = if catalog::businesses().is_empty() {
        let loading = !s.cloud.enabled || s.cloud.catalog_loading;
        centered_empty(
            "home-map-empty",
            if loading {
                "Cargando negocios"
            } else {
                "Sin negocios disponibles"
            },
            if loading {
                "El mapa mostrará los negocios cuando cargue el catálogo."
            } else {
                "No hay negocios para mostrar en el mapa."
            },
            s,
            t,
        )
    } else if listed.is_empty() {
        centered_empty(
            "home-map-empty",
            "Sin ubicaciones de negocios",
            "Los negocios aparecerán en el mapa cuando tengan coordenadas.",
            s,
            t,
        )
    } else {
        let businesses = catalog::businesses();
        let mut list = col()
            .key("home-map-businesses")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(14.0)
            .pb(32.0)
            .px(8.0)
            .gap(2.0);
        for idx in listed {
            if let Some(business) = businesses.get(idx) {
                list = list.child(business_row(s, t, business, idx));
            }
        }
        list
    };

    col()
        .key("home-map-list")
        .grow(1.0)
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .transition(rune::Transition::none())
        .child(header)
        .child(body)
}

fn centered_empty(
    key: &'static str,
    title: &str,
    hint: &str,
    s: &State,
    t: &Tokens,
) -> El {
    let loading = catalog::businesses().is_empty() && (!s.cloud.enabled || s.cloud.catalog_loading);
    let icon_ref: &'static Icon = if loading { &STORE_ICON } else { &MAP_PIN_ICON };
    col()
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .px(18.0)
        .center()
        .child(crate::ui::empty_block(
            key, icon_ref, title, hint, None, t,
        ))
}

fn business_row(s: &State, t: &Tokens, b: &Business, idx: usize) -> El {
    let photo = s.photos.as_ref().and_then(|p| p.business(idx));
    let meta = business_meta(s, idx, b);
    let name = b.name.clone();
    let label = format!("Ver productos de {name}");
    let help = format!("{name} · {meta}");
    interactive(
        row()
            .key(format!("home-map-business-{idx}"))
            .role("button")
            .label(label)
            .help(help)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .h(60.0)
            .px(8.0)
            .gap(10.0)
            .radius(14.0)
            .center_y()
            .fill(t.panel)
            .hover(t.hover)
            .hover_fill(t.hover)
            .press(t.press)
            .press_fill(t.press)
            .on_press(move |state: &mut State| open_business(state, idx))
            .child(
                el().key("home-map-business-thumb")
                    .size(42.0, 42.0)
                    .radius(11.0)
                    .continuous_corners()
                    .clip_rounded(11.0)
                    .fill(t.control_strong)
                    .child(crate::home::image_el(photo.as_ref(), t)),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(name.clone())
                            .font(theme::TAB_LABEL)
                            .color(t.text)
                            .max_lines(1)
                            .truncate()
                            .help_when_truncated(name),
                    )
                    .child(
                        text(meta)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .max_lines(1)
                            .truncate(),
                    ),
            )
            .child(icon(&CHEVRON_RIGHT_ICON, 14.0).color(t.text_secondary)),
    )
}

fn business_detail(s: &State, t: &Tokens, idx: usize) -> El {
    let businesses = catalog::businesses();
    let Some(business) = businesses.get(idx) else {
        return centered_empty(
            "home-map-empty",
            "Negocio no disponible",
            "Vuelve a la lista para elegir otro negocio.",
            s,
            t,
        );
    };
    let name = business.name.clone();
    let meta = business_meta(s, idx, business);
    let header = row()
        .key("home-map-detail-head")
        .w_full()
        .px(10.0)
        .pt(11.0)
        .pb(9.0)
        .gap(8.0)
        .center_y()
        .child(
            interactive(
                el().key("home-map-card-back")
                    .role("button")
                    .label("Volver a los negocios")
                    .help("Volver a la lista de negocios")
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .size(32.0, 32.0)
                    .radius(16.0)
                    .continuous_corners()
                    .center()
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .hover_fill(t.control_strong)
                    .press(t.press)
                    .on_press(|state: &mut State| state.home_map_business = None)
                    .child(icon(&CHEVRON_LEFT_ICON, 15.0).color(t.text)),
            ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(name.clone())
                        .font(theme::PANEL_TITLE)
                        .color(t.text)
                        .max_lines(1)
                        .truncate()
                        .help_when_truncated(name),
                )
                .child(
                    text(meta)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .max_lines(1)
                        .truncate(),
                ),
        )
        .child(card_minimize_button(t));

    let product_ids = index::business_products(idx);
    let body: El = if product_ids.is_empty() {
        centered_empty(
            "home-map-empty",
            "Sin productos",
            "Este negocio aún no tiene productos publicados.",
            s,
            t,
        )
    } else {
        let products = catalog::products();
        let mut list = col()
            .key("home-map-products")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(14.0)
            .pb(32.0)
            .px(8.0)
            .gap(2.0);
        for &product_idx in product_ids.iter() {
            if let Some(product) = products.get(product_idx) {
                list = list.child(product_row(s, t, product_idx, product));
            }
        }
        list
    };

    col()
        .key("home-map-detail")
        .grow(1.0)
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .transition(rune::Transition::none())
        .child(header)
        .child(body)
}

fn product_row(s: &State, t: &Tokens, idx: usize, p: &crate::catalog::Product) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let name = p.name.clone();
    let price = crate::home::format_price(p.price);
    let label = format!("Abrir {name}, {price}");
    let help = format!("{name} · {price}");
    interactive(
        row()
            .key(format!("home-map-product-{idx}"))
            .role("button")
            .label(label)
            .help(help)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .h(56.0)
            .px(8.0)
            .gap(10.0)
            .radius(14.0)
            .center_y()
            .fill(t.panel)
            .hover(t.hover)
            .hover_fill(t.hover)
            .press(t.press)
            .press_fill(t.press)
            .on_press(move |state: &mut State| state.open_product(idx))
            .child(
                el().key("home-map-product-thumb")
                    .size(42.0, 42.0)
                    .radius(10.0)
                    .continuous_corners()
                    .clip_rounded(10.0)
                    .fill(t.control_strong)
                    .child(crate::home::image_el(photo.as_ref(), t)),
            )
            .child(
                text(name.clone())
                    .font(theme::TAB_LABEL)
                    .color(t.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .max_lines(2)
                    .help_when_truncated(name),
            )
            .child(
                text(price)
                    .font(theme::PRICE)
                    .color(t.text)
                    .shrink(),
            )
            .child(icon(&CHEVRON_RIGHT_ICON, 13.0).color(t.text_secondary)),
    )
}
