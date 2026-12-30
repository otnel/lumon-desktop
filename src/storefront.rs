//! Storefront — dedicated business page (Cliente).
//!
//! Opens in the left panel while `State::business_view` is set. The header is
//! the real business identity: photo, category, rating, distance from the
//! selected zone, prep time and address — no invented hours or reviews. Shoppers
//! search within the business and filter by the subcategories actually present
//! in its products; results render in an adaptive grid backed by the shared
//! catalog index (`src/index.rs`). Empty and filtered-empty states are honest
//! and actionable.

use rune::{Align, El, ScrollSpec, col, el, icon, row, text, text_input};

use crate::State;
use crate::catalog::{self, Business, Product};
use crate::home::image_el;
use crate::icons::{
    CHEVRON_LEFT_ICON, MAP_PIN_ICON, SEARCH_ICON, STAR_ICON, STORE_ICON,
    X_ICON,
};
use crate::index;
use crate::location;
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

const BANNER_H: f32 = 176.0;
/// Minimum card width for the storefront product grid.
const GRID_MIN_W: f32 = 220.0;

pub(crate) struct Listing {
    subcategories: Vec<String>,
    effective_category: usize,
    visible: Vec<usize>,
    all_count: usize,
    sub_counts: Vec<usize>,
}

/// Dedicated business storefront rendered in the left panel.
pub fn panel(s: &State, t: &Tokens, biz_idx: usize, width: f32) -> El {
    let businesses = catalog::businesses();
    let Some(business) = businesses.get(biz_idx) else {
        return unavailable_panel(t);
    };

    let zone_name = location::user_label(s);
    let distance = index::business_distance(location::user_point(s), biz_idx);

    let business_products = index::business_products(biz_idx);
    let total = business_products.len();
    let query_active = !s.storefront_query.text.trim().is_empty();
    let listing = s.results.storefront.get(s, || {
        let subcategories = business_subcategories(&business_products);
        let products = catalog::products();

        // 1-based index into the sorted subcategory list; stale indices fall back
        // to "Todas" so a chip can never filter against a category that is absent.
        let effective_category =
            if s.storefront_category >= 1 && s.storefront_category <= subcategories.len() {
                s.storefront_category
            } else {
                0
            };
        let selected_sub = effective_category
            .checked_sub(1)
            .and_then(|pos| subcategories.get(pos))
            .map(String::as_str);

        let trimmed_query = s.storefront_query.text.trim();
        let folded_query = index::fold(trimmed_query);
        let query_match = |p: &Product| -> bool {
            folded_query.is_empty()
                || index::fold(&p.name).contains(folded_query.as_str())
                || index::fold(&p.category).contains(folded_query.as_str())
        };

        let mut visible = Vec::new();
        let mut counts = std::collections::HashMap::new();
        let mut all_count = 0;
        for &idx in business_products.iter() {
            let p = &products[idx];
            if query_match(p) {
                all_count += 1;
                *counts.entry(p.category.trim()).or_insert(0usize) += 1;
                if selected_sub.is_none_or(|name| name == p.category.trim()) {
                    visible.push(idx);
                }
            }
        }
        let sub_counts = subcategories
            .iter()
            .map(|name| counts.get(name.as_str()).copied().unwrap_or(0))
            .collect();
        Listing {
            subcategories,
            effective_category,
            visible,
            all_count,
            sub_counts,
        }
    });
    let effective_category = listing.effective_category;
    let visible = &listing.visible;
    let filters_dirty = query_active || effective_category != 0;

    let count_label = if filters_dirty {
        format!("{} de {}", visible.len(), products_label(total))
    } else {
        products_label(total)
    };

    let mut controls = col()
        .key("storefront-controls")
        .w_full()
        .gap(8.0)
        .child(search_capsule(s, t, business, query_active));
    if !listing.subcategories.is_empty() {
        controls = controls.child(category_rail(
            &listing.subcategories,
            &listing.sub_counts,
            listing.all_count,
            effective_category,
            t,
        ));
    }

    let mut header_meta = row().key("storefront-header-meta").center_y().gap(8.0);
    if !listing.subcategories.is_empty() {
        header_meta = header_meta.child(crate::ui::rail_nav("storefront-cats", t));
    }
    if filters_dirty && !visible.is_empty() {
        header_meta = header_meta.child(header_clear_chip(t));
    }
    header_meta = header_meta.child(count_pill(count_label, t));

    let products_body = if visible.is_empty() {
        empty_state(total, filters_dirty, t)
    } else {
        let limit = s.storefront_limit.max(24);
        let keys = listing.clone();
        let tiles = listing.clone();
        let tokens = *t;
        let grid = col()
            .key("storefront-grid")
            .w_full()
            .gap(12.0)
            .virtual_grid(
                visible.len().min(limit),
                (
                    crate::ui::grid_width(width, GRID_MIN_W),
                    crate::marketplace_ui::PRODUCT_CARD_H,
                ),
                move |_: &State, i| format!("storefront-product-{}", keys.visible[i]).into(),
                move |state: &State, i| {
                    let idx = tiles.visible[i];
                    product_card(state, idx, &catalog::products()[idx], &tokens)
                },
            )
            .virtual_overscan(1.0, 0.5);
        let mut block = col().w_full().gap(10.0).child(grid);
        if visible.len() > limit {
            block = block.child(
                row().w_full().justify_center().child(interactive(
                    row()
                        .key("storefront-more")
                        .role("button")
                        .label(format!(
                            "Cargar más productos, {} restantes",
                            visible.len() - limit
                        ))
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, t.focus)
                        .h(40.0)
                        .px(16.0)
                        .radius(crate::ui::CONTROL_RADIUS)
                        .center_y()
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .hover(t.hover)
                        .hover_fill(t.control_strong)
                        .press(t.press)
                        .on_press(|state: &mut State| state.storefront_limit += 24)
                        .child(text("Cargar más").font(theme::TAB_LABEL).color(t.text)),
                )),
            );
        }
        block
    };

    let products_section = col()
        .key("storefront-products")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .key("storefront-products-header")
                .w_full()
                .center_y()
                .justify_end()
                .flex_wrap()
                .gap(8.0)
                .child(header_meta),
        )
        .child(products_body);

    let count = visible.len();
    let mut content = col()
        .key("storefront-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .on_scroll_tail_gap_if(260.0, move |state: &mut State, far| {
            if far || state.business_view != Some(biz_idx) || state.storefront_limit >= count {
                return false;
            }
            state.storefront_limit = state.storefront_limit.max(24).saturating_add(24);
            true
        })
        .pb(32.0)
        .gap(14.0)
        .child(toolbar(&zone_name, t))
        .child(identity_banner(
            s, t, biz_idx, business, distance, &zone_name,
        ));
    if !filters_dirty && !s.cloud.discovery.offers.is_empty() {
        content = content.child(crate::deals::offer_section(s, t, Some(biz_idx)));
    }
    let content = content.child(controls).child(products_section);
    let content = if visible.len() > s.storefront_limit.max(24) {
        content
    } else {
        content.child(crate::cloud::discovery_footer(s, t))
    };

    panel_shell("panel-left", t).child(content)
}

/// Toolbar above the banner: back to the previous view and the zone used as
/// the distance reference.
fn toolbar(zone_name: &str, t: &Tokens) -> El {
    row()
        .key("storefront-toolbar")
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(back_button(t))
        .child(interactive(
            row()
                .key("storefront-location")
                .role("button")
                .label(format!("Cambiar ubicación, actual: {zone_name}"))
                .help("Cambiar ubicación")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(28.0)
                .px(10.0)
                .gap(6.0)
                .radius(14.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .hover_fill(t.control_strong)
                .on_press(|state: &mut State| location::open_modal(state))
                .child(icon(&MAP_PIN_ICON, 12.0).color(t.accent_text))
                .child(
                    text(zone_name.to_string())
                        .font(theme::TAB_LABEL)
                        .color(t.text),
                ),
        ))
}

fn back_button(t: &Tokens) -> El {
    interactive(
        row()
            .key("storefront-back")
            .role("button")
            .label("Volver")
            .help("Volver")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .pl(8.0)
            .pr(12.0)
            .gap(6.0)
            .radius(16.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(|state: &mut State| state.close_storefront())
            .child(icon(&CHEVRON_LEFT_ICON, 14.0).color(t.text_secondary))
            .child(text("Volver").font(theme::TAB_LABEL).color(t.text)),
    )
}

/// Business identity header: real photo over a dark bottom scrim with the
/// category, rating, name, distance from the selected zone, prep time and
/// address. Values come only from `catalog.rs` and the selected zone.
fn identity_banner(
    s: &State,
    t: &Tokens,
    biz_idx: usize,
    business: &Business,
    distance_km: f32,
    zone_name: &str,
) -> El {
    let photo = s
        .photos
        .as_ref()
        .and_then(|photos| photos.business_large(biz_idx));
    let distance = if distance_km.is_finite() {
        format!("{distance_km:.1} km").replace('.', ",")
    } else {
        "—".to_string()
    };
    let rating = format_rating(business.rating, business.rating_count);
    let address = display_address(business);
    let reach = if distance_km.is_finite() {
        format!(
            "{distance} desde {zone_name} · {} min",
            business.prep_minutes
        )
    } else {
        format!("{} min · ubicación no definida", business.prep_minutes)
    };

    let warm_black = rune::Color::srgb_u8(0x12, 0x11, 0x10);
    let scrim = el()
        .key("storefront-banner-scrim")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, rune::Color::TRANSPARENT),
                (0.18, warm_black.alpha(0.61)),
                (0.64, warm_black.alpha(0.72)),
                (1.0, warm_black.alpha(0.92)),
            ],
        );

    let mut banner_pills = row()
        .key("storefront-banner-pills")
        .center_y()
        .gap(6.0)
        .child(icon(&STAR_ICON, 11.0).color(rune::Color::WHITE))
        .child(
            text(format!("{} · {rating}", business.category))
                .font(theme::CAPTION)
                .color(rune::Color::WHITE),
        );
    if let Some(open) = business.is_open {
        banner_pills = banner_pills.child(crate::marketplace_ui::availability_badge(
            "storefront-status".to_string(),
            open,
            t,
        ));
    }

    let overlay = col()
        .key("storefront-banner-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(14.0)
        .gap(4.0)
        .justify_end()
        .child(banner_pills)
        .child(
            text(business.name.clone())
                .font(theme::PRODUCT_TITLE)
                .color(rune::Color::WHITE)
                .wrap()
                .max_lines(2)
                .help_when_truncated(business.name.clone()),
        )
        .child(
            text(reach.clone())
                .font(theme::CAPTION)
                .color(rune::Color::WHITE)
                .truncate()
                .help_when_truncated(reach),
        )
        .child(
            row()
                .key("storefront-address")
                .w_full()
                .center_y()
                .gap(5.0)
                .child(icon(&MAP_PIN_ICON, 11.0).color(rune::Color::WHITE.alpha(0.78)))
                .child(
                    text(address.to_string())
                        .font(theme::CAPTION)
                        .color(rune::Color::WHITE)
                        .truncate()
                        .help_when_truncated(address)
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );

    col()
        .key("storefront-banner")
        .w_full()
        .h(BANNER_H)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(14.0)
        .child(
            el().key("storefront-banner-photo")
                .w_full()
                .h_full()
                .child(image_el(photo.as_ref(), t)),
        )
        .child(scrim)
        .child(overlay)
}

/// Search capsule scoped to this business; clearing restores the full grid.
fn search_capsule(s: &State, t: &Tokens, business: &Business, query_active: bool) -> El {
    let mut capsule = row()
        .key("storefront-search")
        .w_full()
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.focus)
        .focus_within_ring_except("storefront-search-clear")
        .px(15.0)
        .gap(10.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 17.0).color(t.text_secondary))
        .child(
            text_input(&s.storefront_query, theme::BODY)
                .key("storefront-search-input")
                .label(format!("Buscar productos en {}", business.name))
                .placeholder("Buscar productos…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.storefront_query),
        );
    if query_active {
        capsule = capsule.child(interactive(
            el().key("storefront-search-clear")
                .role("button")
                .label("Limpiar búsqueda")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .size(26.0, 26.0)
                .radius(13.0)
                .center()
                .fill(t.control_strong)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| state.storefront_query.replace_text(""))
                .child(icon(&X_ICON, 13.0).color(t.text_secondary)),
        ));
    }
    capsule
}

/// Subcategory chips derived from this business' products, sorted by name.
fn category_rail(
    subcategories: &[String],
    sub_counts: &[usize],
    all_count: usize,
    selected: usize,
    t: &Tokens,
) -> El {
    let mut rail = crate::ui::rail("storefront-cats")
        .gap(6.0)
        .child(filter_chip(
            "storefront-cat-all".to_string(),
            "Todas".to_string(),
            format!("Todas las categorías, {}", products_label(all_count)),
            all_count,
            selected == 0,
            t,
            |state: &mut State| state.storefront_category = 0,
        ));
    for (pos, name) in subcategories.iter().enumerate() {
        let n = pos + 1;
        let count = sub_counts.get(pos).copied().unwrap_or(0);
        rail = rail.child(filter_chip(
            format!("storefront-cat-{n}"),
            name.clone(),
            format!("{name}, {}", products_label(count)),
            count,
            selected == n,
            t,
            move |state: &mut State| state.storefront_category = n,
        ));
    }
    rail
}

fn filter_chip(
    key: String,
    label: String,
    aria: String,
    count: usize,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let name_fg = if selected { t.accent_text } else { t.text };
    let count_fg = if selected {
        t.accent_text
    } else {
        t.text_secondary
    };
    interactive(
        row()
            .key(key)
            .role("button")
            .scroll_snap_align_xy(rune::ScrollSnapAlign::Start, rune::ScrollSnapAlign::None)
            .label(aria)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(12.0)
            .gap(6.0)
            .radius(16.0)
            .center_y()
            .fill(if selected { t.accent_soft } else { t.control })
            .border(1.0, if selected { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_wash
            } else {
                t.control_strong
            })
            .press_fill(if selected { t.accent_wash } else { t.press })
            .hover_group()
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(name_fg))
            .child(
                text(count.to_string())
                    .font(theme::CHIP_SUB)
                    .color(count_fg)
                    .group_color(if selected {
                        t.accent_text
                    } else {
                        t.text
                    }),
            ),
    )
}

/// Shared quiet product card.
fn product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    crate::marketplace_ui::product_card(
        s,
        idx,
        p,
        t,
        crate::marketplace_ui::ProductCardOptions::storefront(),
    )
}

/// Bottom scrim over a product photo so overlay pills stay legible.
fn photo_scrim(top: f32, height: f32, t: &Tokens) -> El {
    el().inert()
        .absolute(0.0, top)
        .w_full()
        .h(height)
        .linear_gradient(
            0.0,
            [
                (0.0, t.panel.alpha(0.55)),
                (0.55, t.panel.alpha(0.22)),
                (1.0, t.panel.alpha(0.0)),
            ],
        )
}

fn empty_state(total: usize, filters_dirty: bool, t: &Tokens) -> El {
    let (glyph, title, body) = if total == 0 {
        (
            &STORE_ICON,
            "Sin productos todavía",
            "Este negocio aún no publica productos en el catálogo.",
        )
    } else {
        (
            &X_ICON,
            "Sin resultados",
            "Prueba con otra categoría o término.",
        )
    };
    let mut out = col()
        .key("storefront-empty")
        .role("status")
        .label(format!("{title}. {body}"))
        .w_full()
        .py(20.0)
        .center()
        .gap(8.0)
        .child(icon(glyph, 34.0).color(t.text_secondary))
        .child(text(title).font(theme::PANEL_TITLE).color(t.text))
        .child(
            text(body)
                .font(theme::BODY)
                .color(t.text_secondary)
                .align(Align::Center)
                .wrap(),
        );
    if filters_dirty {
        out = out.child(interactive(
            row()
                .key("storefront-clear")
                .role("button")
                .label("Limpiar filtros")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(40.0)
                .px(14.0)
                .gap(6.0)
                .radius(crate::ui::CONTROL_RADIUS)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(clear_filters)
                .child(icon(&X_ICON, 12.0).color(t.accent_text))
                .child(
                    text("Limpiar filtros")
                        .font(theme::TAB_LABEL)
                        .color(t.accent_text),
                ),
        ));
    }
    out
}

fn header_clear_chip(t: &Tokens) -> El {
    interactive(
        row()
            .key("storefront-clear")
            .role("button")
            .label("Limpiar filtros")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(28.0)
            .px(11.0)
            .gap(6.0)
            .radius(14.0)
            .center_y()
            .fill(t.accent_soft)
            .hover(t.hover)
            .press(t.press)
            .on_press(clear_filters)
            .child(
                text("Limpiar filtros")
                    .font(theme::TAB_LABEL)
                    .color(t.accent_text),
            )
            .child(icon(&X_ICON, 12.0).color(t.accent_text)),
    )
}

fn count_pill(label: String, t: &Tokens) -> El {
    crate::ui::count_text(label, t)
}

fn unavailable_panel(t: &Tokens) -> El {
    let content = col()
        .key("storefront-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .pb(32.0)
        .gap(14.0)
        .child(row().child(back_button(t)))
        .child(
            col()
                .key("storefront-empty")
                .role("status")
                .label("Negocio no disponible. Vuelve al catálogo para elegir otro negocio.")
                .w_full()
                .py(40.0)
                .center()
                .gap(8.0)
                .child(icon(&STORE_ICON, 34.0).color(t.text_secondary))
                .child(
                    text("Negocio no disponible")
                        .font(theme::PANEL_TITLE)
                        .color(t.text),
                )
                .child(
                    text("Vuelve al catálogo para elegir otro negocio.")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .align(Align::Center)
                        .wrap(),
                ),
        );
    panel_shell("panel-left", t).child(content)
}

fn clear_filters(state: &mut State) {
    state.storefront_query.replace_text("");
    state.storefront_category = 0;
}

/// Distinct subcategories of this business' products, sorted accent-insensitively.
fn business_subcategories(products: &[usize]) -> Vec<String> {
    let mut unique = std::collections::HashSet::new();
    let catalog = catalog::products();
    for idx in products {
        let Some(p) = catalog.get(*idx) else {
            continue;
        };
        let name = p.category.trim();
        if name.is_empty() {
            continue;
        }
        unique.insert(name);
    }
    let mut out: Vec<_> = unique.into_iter().map(str::to_owned).collect();
    out.sort_by_cached_key(|name| (index::fold(name), name.clone()));
    out
}

/// One-line card caption: the product description when present, otherwise the
/// honest catalog sector. Newlines collapse so the caption clamps cleanly.
fn product_caption(p: &Product) -> String {
    if p.description.trim().is_empty() {
        p.sector.to_string()
    } else {
        p.description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn display_address(business: &Business) -> &str {
    let address = if business.address.trim().is_empty() {
        business.city.as_str()
    } else {
        business.address.as_str()
    };
    if address.trim().is_empty() {
        "Sin dirección registrada"
    } else {
        address
    }
}

fn products_label(count: usize) -> String {
    match count {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    }
}

/// Rating label in Costa Rican format: `5,0 (3)`, or `Nuevo` with zero reviews.
fn format_rating(average: f32, count: u32) -> String {
    if count == 0 {
        "Nuevo".to_string()
    } else {
        let star = format!("{average:.1}").replace('.', ",");
        match count {
            1 => format!("{star} (1)"),
            n => format!("{star} ({n})"),
        }
    }
}
