//! Storefront — dedicated business page (Cliente).
//!
//! Opens in the left panel while `State::business_view` is set. The header is
//! the real business identity: photo, category, rating, distance from the
//! selected zone, prep time and address — no invented hours or reviews. Shoppers
//! search within the business and filter by the subcategories actually present
//! in its products; results render in an adaptive grid backed by the shared
//! catalog index (`src/index.rs`). Empty and filtered-empty states are honest
//! and actionable.

use rune::{Align, El, ScrollSpec, col, el, icon, row, spacer, text, text_input};

use crate::State;
use crate::catalog::{self, Business, Product};
use crate::home::{format_price, image_el, section_heading};
use crate::icons::{
    CHEVRON_LEFT_ICON, HEART_ICON, MAP_PIN_ICON, PLUS_ICON, SEARCH_ICON, STAR_ICON, STORE_ICON,
    X_ICON,
};
use crate::index;
use crate::location;
use crate::notifications::{self, NoticeKind};
use crate::shop::CartItem;
use crate::theme::{self, Tokens};
use crate::toasts::{self, ToastKind};
use crate::view::{interactive, panel_shell};

const BANNER_H: f32 = 176.0;
const PRODUCT_PHOTO_H: f32 = 124.0;
const PRODUCT_CARD_H: f32 = 240.0;
/// Minimum card width for the storefront product grid.
const GRID_MIN_W: f32 = 220.0;

/// Dedicated business storefront rendered in the left panel.
pub fn panel(s: &State, t: &Tokens, biz_idx: usize) -> El {
    let Some(business) = catalog::BUSINESSES.get(biz_idx) else {
        return unavailable_panel(t);
    };

    let zone_idx = s.zone.min(location::ZONES.len().saturating_sub(1));
    let zone_name = location::ZONES
        .get(zone_idx)
        .map_or("Limón", |zone| zone.name);
    let distance = index::business_distance(zone_idx, biz_idx);

    let business_products = index::business_products(biz_idx);
    let total = business_products.len();
    let subcategories = business_subcategories(business_products);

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
    let query_active = !trimmed_query.is_empty();
    let folded_query = index::fold(trimmed_query);
    let query_match = |p: &Product| -> bool {
        folded_query.is_empty()
            || index::fold(p.name).contains(folded_query.as_str())
            || index::fold(p.category).contains(folded_query.as_str())
    };

    let visible: Vec<usize> = business_products
        .iter()
        .copied()
        .filter(|idx| {
            catalog::PRODUCTS.get(*idx).is_some_and(|p| {
                query_match(p) && selected_sub.is_none_or(|name| p.category.trim() == name)
            })
        })
        .collect();
    let filters_dirty = query_active || effective_category != 0;

    let all_count = business_products
        .iter()
        .copied()
        .filter(|idx| catalog::PRODUCTS.get(*idx).is_some_and(|p| query_match(p)))
        .count();
    let sub_counts: Vec<usize> = subcategories
        .iter()
        .map(|name| {
            business_products
                .iter()
                .copied()
                .filter(|idx| {
                    catalog::PRODUCTS
                        .get(*idx)
                        .is_some_and(|p| p.category.trim() == name.as_str() && query_match(p))
                })
                .count()
        })
        .collect();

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
    if !subcategories.is_empty() {
        controls = controls.child(category_rail(
            &subcategories,
            &sub_counts,
            all_count,
            effective_category,
            t,
        ));
    }

    let mut header_meta = row().key("storefront-header-meta").center_y().gap(8.0);
    if filters_dirty && !visible.is_empty() {
        header_meta = header_meta.child(header_clear_chip(t));
    }
    header_meta = header_meta.child(count_pill(count_label, t));

    let products_body = if visible.is_empty() {
        empty_state(total, filters_dirty, t)
    } else {
        // `auto_fill_columns` keeps each card at one column's width even when a
        // filter narrows the result to a single product (unlike auto-fit, which
        // would stretch it across the whole panel).
        let limit = s.storefront_limit.max(24);
        let mut grid = el()
            .key("storefront-grid")
            .w_full()
            .auto_fill_columns(GRID_MIN_W)
            .gap(10.0);
        for idx in visible.iter().take(limit) {
            if let Some(product) = catalog::PRODUCTS.get(*idx) {
                grid = grid.child(product_card(s, *idx, product, t));
            }
        }
        let mut block = col().w_full().gap(10.0).child(grid);
        if visible.len() > limit {
            block = block.child(
                row().w_full().justify_center().child(
                    interactive(
                        row()
                            .key("storefront-more")
                            .role("button")
                            .label(format!("Cargar más productos, {} restantes", visible.len() - limit))
                            .focusable(true)
                            .press_on_return()
                            .focus_ring(2.0, 2.0, t.accent)
                            .h(34.0)
                            .px(16.0)
                            .radius(17.0)
                            .center_y()
                            .fill(t.control)
                            .border(1.0, t.panel_border)
                            .border_layout()
                            .hover(t.hover)
                            .hover_fill(t.control_strong)
                            .press(t.press)
                            .on_press(|state: &mut State| state.storefront_limit += 24)
                            .child(
                                text("Cargar más")
                                    .font(theme::TAB_LABEL)
                                    .color(t.text),
                            ),
                    ),
                ),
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
                .justify_between()
                .flex_wrap()
                .gap(8.0)
                .child(section_heading("CATÁLOGO", "Productos", t))
                .child(header_meta),
        )
        .child(products_body);

    let content = col()
        .key("storefront-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(toolbar(zone_name, t))
        .child(identity_banner(
            s, t, biz_idx, business, distance, zone_name,
        ))
        .child(controls)
        .child(products_section);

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
                .focus_ring(2.0, 2.0, t.accent)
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
                .on_press(|state: &mut State| state.location_modal = true)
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
            .focus_ring(2.0, 2.0, t.accent)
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
            .on_press(|state: &mut State| state.business_view = None)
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
        .and_then(|photos| photos.business(biz_idx));
    let distance = format!("{distance_km:.1} km").replace('.', ",");
    let rating = format_rating(business.rating, business.rating_count);
    let address = display_address(business);
    let reach = format!(
        "{distance} desde {zone_name} · {} min",
        business.prep_minutes
    );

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
                (0.30, rune::Color::BLACK.alpha(0.0)),
                (0.64, rune::Color::BLACK.alpha(0.52)),
                (1.0, rune::Color::BLACK.alpha(0.92)),
            ],
        );

    let overlay = col()
        .key("storefront-banner-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(14.0)
        .gap(4.0)
        .justify_end()
        .child(
            row()
                .key("storefront-banner-pills")
                .center_y()
                .gap(6.0)
                .child(
                    row()
                        .key("storefront-category")
                        .h(22.0)
                        .px(8.0)
                        .radius(11.0)
                        .center_y()
                        .fill(t.accent)
                        .child(
                            text(business.category)
                                .font(theme::SMALL_BOLD)
                                .color(t.on_accent),
                        ),
                )
                .child(
                    row()
                        .key("storefront-rating")
                        .h(22.0)
                        .px(8.0)
                        .gap(4.0)
                        .radius(11.0)
                        .center_y()
                        .fill(t.panel)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(icon(&STAR_ICON, 11.0).color(t.warning))
                        .child(text(rating).font(theme::CHIP_SUB).color(t.text)),
                ),
        )
        .child(
            text(business.name)
                .font(theme::SECTION_TITLE)
                .color(rune::Color::WHITE)
                .wrap()
                .max_lines(2)
                .help_when_truncated(business.name),
        )
        .child(
            text(reach.clone())
                .font(theme::CAPTION)
                .color(rune::Color::WHITE.alpha(0.88))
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
                        .color(rune::Color::WHITE.alpha(0.88))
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
                .child(image_el(photo, t)),
        )
        .child(scrim)
        .child(overlay)
}

/// Search capsule scoped to this business; clearing restores the full grid.
fn search_capsule(s: &State, t: &Tokens, business: &Business, query_active: bool) -> El {
    let mut capsule = row()
        .key("storefront-search")
        .w_full()
        .h(46.0)
        .radius(23.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.accent)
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
                .focus_ring(2.0, 2.0, t.accent)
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
    let mut rail = row()
        .key("storefront-cats")
        .w_full()
        .scroll_x()
        .scroll_edge_fade(16.0)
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
    let name_fg = if selected { t.on_accent } else { t.text };
    let count_fg = if selected {
        t.on_accent.alpha(0.78)
    } else {
        t.text_secondary
    };
    interactive(
        row()
            .key(key)
            .role("button")
            .label(aria)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(32.0)
            .px(12.0)
            .gap(6.0)
            .radius(16.0)
            .center_y()
            .fill(if selected { t.accent } else { t.control })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .hover_border(if selected { t.accent_hover } else { t.accent })
            .press_fill(if selected { t.accent_press } else { t.press })
            .press_border(if selected { t.accent_press } else { t.accent })
            .hover_group()
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(name_fg))
            .child(
                text(count.to_string())
                    .font(theme::CHIP_SUB)
                    .color(count_fg)
                    .group_color(if selected {
                        t.on_accent.alpha(0.78)
                    } else {
                        t.text
                    }),
            ),
    )
}

/// Fluid product card matching the marketplace product-card anatomy: photo
/// overlays (options, favorite, price, quick-add) and an eyebrow/name/caption
/// body. The card fills its grid column so every row stays uniform.
fn product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    let price = format_price(p.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let favorite = s.favorites.contains(&idx);
    let has_options = !p.options.is_empty();
    let option_count: usize = p.options.iter().map(|group| group.choices.len()).sum();
    let quick_price = p.price;
    let caption = product_caption(p);

    let fav_label = if favorite {
        format!("Quitar de favoritos: {}", p.name)
    } else {
        format!("Guardar en favoritos: {}", p.name)
    };
    let fav_name = p.name.to_string();
    let fav_business = p.business.to_string();
    let heart = interactive(
        el().key(format!("fav-{idx}"))
            .role("button")
            .label(fav_label.clone())
            .help(fav_label)
            .checked(favorite)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .hover_alone()
            .size(26.0, 26.0)
            .radius(13.0)
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .press_scale(0.9)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if let Some(pos) = state.favorites.iter().position(|saved| *saved == idx) {
                    state.favorites.remove(pos);
                    toasts::push(state, tx, "Quitado de favoritos", ToastKind::Info);
                } else {
                    state.favorites.push(idx);
                    toasts::push(state, tx, "Guardado en favoritos", ToastKind::Success);
                    notifications::push(
                        state,
                        tx,
                        "Guardado en favoritos",
                        format!("{fav_name} · {fav_business}"),
                        NoticeKind::Favorite,
                    );
                }
            })
            .child(icon(&HEART_ICON, 13.0).color(if favorite {
                t.danger
            } else {
                t.text_secondary
            })),
    );

    let quick_label = if has_options {
        format!("Elegir opciones de {}", p.name)
    } else {
        format!("Agregar {} al carrito", p.name)
    };
    let quick_add = interactive(
        el().key(format!("quick-add-{idx}"))
            .role("button")
            .label(quick_label.clone())
            .help(quick_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .hover_alone()
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(t.accent)
            .border(1.5, t.on_accent.alpha(0.6))
            .border_layout()
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .press_scale(0.92)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if has_options {
                    state.open_product(idx);
                } else {
                    state.cart.push(CartItem {
                        product_idx: idx,
                        qty: 1,
                        choices: Vec::new(),
                        unit_price: quick_price,
                    });
                    toasts::push(state, tx, "Agregado al carrito", ToastKind::Success);
                }
            })
            .child(icon(&PLUS_ICON, 14.0).color(t.on_accent)),
    );

    let mut top_overlay = row()
        .absolute(0.0, 8.0)
        .w_full()
        .px(8.0)
        .items_start()
        .gap(6.0);
    if has_options {
        top_overlay = top_overlay.child(
            row()
                .key("product-options-pill")
                .h(20.0)
                .px(7.0)
                .radius(10.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(format!("{option_count} opciones"))
                        .font(theme::CHIP_SUB)
                        .color(t.accent_text),
                ),
        );
    }
    top_overlay = top_overlay.child(spacer()).child(heart);

    let bottom_overlay = row()
        .absolute(0.0, PRODUCT_PHOTO_H - 8.0 - 28.0)
        .w_full()
        .h(28.0)
        .px(8.0)
        .items_end()
        .gap(6.0)
        .child(
            row()
                .key("product-price-pill")
                .h(24.0)
                .px(8.0)
                .radius(12.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(text(price.clone()).font(theme::PRICE).color(t.text)),
        )
        .child(spacer())
        .child(quick_add);

    let mut card_label = format!("{} — {} — {} — {}", p.name, p.business, price, p.category);
    if has_options {
        card_label.push_str(&format!(" — {option_count} opciones"));
    }

    interactive(
        col()
            .key(format!("storefront-product-{idx}"))
            .role("button")
            .label(card_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .min_w(0.0)
            .h(PRODUCT_CARD_H)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.open_product(idx);
            })
            .child(
                el().key("storefront-product-photo")
                    .w_full()
                    .h(PRODUCT_PHOTO_H)
                    .corners([14.0, 14.0, 0.0, 0.0])
                    .clip_rounded(14.0)
                    .child(image_el(photo, t))
                    .child(photo_scrim(PRODUCT_PHOTO_H - 64.0, 64.0, t))
                    .child(top_overlay)
                    .child(bottom_overlay),
            )
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(10.0)
                    .gap(2.0)
                    .child(
                        text(p.category)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate()
                            .help_when_truncated(p.category),
                    )
                    .child(
                        text(p.name)
                            .font(theme::CARD_TITLE)
                            .color(t.text)
                            .wrap()
                            .max_lines(2)
                            .help_when_truncated(p.name),
                    )
                    .child(spacer())
                    .child(
                        text(caption.clone())
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate()
                            .help_when_truncated(caption),
                    ),
            ),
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
            "Prueba con otra categoría o término de búsqueda.",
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
                .focus_ring(2.0, 2.0, t.accent)
                .h(34.0)
                .px(14.0)
                .gap(6.0)
                .radius(17.0)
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
            .focus_ring(2.0, 2.0, t.accent)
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
    row()
        .h(24.0)
        .px(10.0)
        .radius(12.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text_secondary))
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
    let mut out: Vec<String> = Vec::new();
    for idx in products {
        let Some(p) = catalog::PRODUCTS.get(*idx) else {
            continue;
        };
        let name = p.category.trim();
        if name.is_empty() {
            continue;
        }
        if !out.iter().any(|existing| existing == name) {
            out.push(name.to_string());
        }
    }
    out.sort_by(|a, b| index::fold(a).cmp(&index::fold(b)).then_with(|| a.cmp(b)));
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
        business.city
    } else {
        business.address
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
