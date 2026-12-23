//! "Para ti" — personalized product picks for the Cliente home.
//!
//! Everything is derived from real session state: the categories of the
//! customer's favorites and the products in their placed orders. Remaining
//! slots fall back to the two most stocked catalog categories, weighted below
//! real history, so the row is never empty or invented.

use rune::{El, LoopSpec, SurfaceFit, col, el, icon, row, text};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::BOLT_ICON;
use crate::theme::{self, Tokens};
use crate::toasts;
use crate::view::interactive;

const PICK_CARD_W: f32 = 250.0;
const PICK_CARD_H: f32 = 92.0;
const PICK_THUMB: f32 = 56.0;
const MAX_PICKS: usize = 6;
const REORDER_CARD_W: f32 = 226.0;
const REORDER_CARD_H: f32 = 80.0;
const REORDER_THUMB: f32 = 56.0;
const MAX_REORDER: usize = 8;

/// Small tonal capsule that reports a real count next to a section title.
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

fn product_count_label(count: usize) -> String {
    match count {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    }
}

/// Personalized "Para ti" section shown on the Cliente home.
pub fn picks_section(s: &State, t: &Tokens) -> El {
    // Affinity set: categories of favorite products and ordered products.
    let mut affinity: Vec<&'static str> = Vec::new();
    let mut has_favorites = false;
    for idx in &s.favorites {
        if let Some(product) = catalog::products().get(*idx) {
            has_favorites = true;
            affinity.push(product.category);
        }
    }
    let mut has_orders = false;
    for order in &s.orders {
        for item in &order.items {
            if let Some(product) = catalog::products().get(item.product_idx) {
                has_orders = true;
                affinity.push(product.category);
            }
        }
    }
    affinity.sort_unstable();
    affinity.dedup();
    let personalized = has_favorites || has_orders;

    // Fallback categories: the two largest real catalog categories. They carry
    // a lower weight than history so remaining slots still have a real reason.
    let fallback_categories: Vec<String> = home::product_categories()
        .into_iter()
        .take(2)
        .map(|(name, _, _)| name)
        .collect();

    // Score every product: affinity category +3, favorite +1, already in cart
    // -2, fallback category +1. Keep all products; the top six by score win
    // (ties keep catalog order).
    let mut scored: Vec<(usize, i32)> = catalog::products()
        .iter()
        .enumerate()
        .map(|(idx, product)| {
            let mut score = 0;
            if affinity.contains(&product.category) {
                score += 3;
            } else if fallback_categories
                .iter()
                .any(|name| name.as_str() == product.category)
            {
                score += 1;
            }
            if s.favorites.contains(&idx) {
                score += 1;
            }
            if s.cart.iter().any(|item| item.product_idx == idx) {
                score -= 2;
            }
            (idx, score)
        })
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.truncate(MAX_PICKS);
    let picks_count = scored.len();
    let count_label = product_count_label(picks_count);

    let (eyebrow, title) = if personalized {
        ("PARA TI", "Elegidos para tu barrio")
    } else {
        ("DESCUBRE", "Lo más pedido del catálogo")
    };

    let header_right = if personalized {
        let caption = match (has_favorites, has_orders) {
            (true, true) => "Según tus favoritos y pedidos",
            (true, false) => "Según tus favoritos",
            _ => "Según tus pedidos",
        };
        row()
            .key("picks-meta")
            .center_y()
            .gap(8.0)
            .child(
                row()
                    .key("picks-personalized")
                    .h(24.0)
                    .px(10.0)
                    .radius(12.0)
                    .gap(5.0)
                    .center_y()
                    .fill(t.accent_soft)
                    .child(icon(&BOLT_ICON, 13.0).color(t.accent_text))
                    .child(
                        text("Personalizado")
                            .font(theme::CHIP_SUB)
                            .color(t.accent_text),
                    ),
            )
            .child(text(caption).font(theme::CAPTION).color(t.text_secondary))
            .child(count_pill(count_label, t))
    } else {
        row()
            .key("picks-meta")
            .center_y()
            .gap(8.0)
            .child(
                text("Agrega favoritos o pedidos para personalizarlo")
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            )
            .child(count_pill(count_label, t))
    };

    let header = row()
        .key("picks-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(home::section_heading(eyebrow, title, t))
        .child(header_right);

    let mut strip = row().key("picks-row").w_full().gap(10.0).scroll_x();
    for (idx, _) in scored {
        strip = strip.child(pick_card(s, idx, t));
    }

    col()
        .key("picks-section")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(strip)
}

fn pick_card(s: &State, idx: usize, t: &Tokens) -> El {
    let product = &catalog::products()[idx];
    let price = home::format_price(product.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));

    let thumb = match photo {
        Some(image) if image.size().is_some() => el()
            .key("pick-photo")
            .size(PICK_THUMB, PICK_THUMB)
            .radius(10.0)
            .clip_rounded(10.0)
            .fill(t.control_strong)
            .child(
                el().key("pick-photo-img")
                    .w_full()
                    .h_full()
                    .pixels_fit(image.pixels(), SurfaceFit::Fill),
            ),
        Some(image) if image.error().is_some() => el()
            .key("pick-photo-skeleton")
            .size(PICK_THUMB, PICK_THUMB)
            .radius(10.0)
            .clip_rounded(10.0)
            .fill(t.control_strong),
        _ => el()
            .key("pick-photo-skeleton")
            .size(PICK_THUMB, PICK_THUMB)
            .radius(10.0)
            .clip_rounded(10.0)
            .fill(t.control_strong)
            .child(
                el().key("pick-photo-shimmer")
                    .absolute(0.0, 0.0)
                    .h_full()
                    .w(100.0)
                    .linear_gradient(
                        1.57,
                        [
                            (0.0, rune::Color::TRANSPARENT),
                            (0.5, t.hover),
                            (1.0, rune::Color::TRANSPARENT),
                        ],
                    )
                    .looping(LoopSpec {
                        delay: 0.0,
                        ..LoopSpec::slide(1.6, [-1.0, 0.0], [3.0, 0.0])
                    }),
            ),
    };

    interactive(
        row()
            .key(format!("pick-{idx}"))
            .role("button")
            .label(format!(
                "{} — {} — {}",
                product.name, product.business, price
            ))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, -2.0, t.accent)
            .w(PICK_CARD_W)
            .h(PICK_CARD_H)
            .py(6.0)
            .px(10.0)
            .gap(8.0)
            .radius(14.0)
            .center_y()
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
            .child(thumb)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .justify_center()
                    .gap(1.0)
                    .child(
                        text(product.category.to_uppercase())
                            .font(theme::EYEBROW)
                            .color(t.accent_text)
                            .truncate(),
                    )
                    .child(
                        text(product.name)
                            .font(theme::CARD_TITLE)
                            .color(t.text)
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(text(price).font(theme::PRICE).color(t.text))
                            .child(
                                text(product.business)
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .truncate()
                                    .grow(1.0)
                                    .min_w(0.0),
                            ),
                    ),
            ),
    )
}

/// "Recientes" — product windows opened this session, newest first (max 8).
/// Hidden entirely when nothing has been opened yet; never invents history.
pub fn recent_section(s: &State, t: &Tokens) -> El {
    let items: Vec<usize> = s
        .recent
        .iter()
        .copied()
        .filter(|idx| catalog::products().get(*idx).is_some())
        .collect();
    if items.is_empty() {
        return el().key("recent-section").hidden(true);
    }
    let count_label = product_count_label(items.len());
    let mut strip = row().key("recent-row").w_full().gap(10.0).scroll_x();
    for &idx in &items {
        let product = &catalog::products()[idx];
        let price = home::format_price(product.price);
        let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
        strip = strip.child(interactive(
            row()
                .key(format!("recent-{idx}"))
                .role("button")
                .label(format!(
                    "{} — {} — {}",
                    product.name, product.business, price
                ))
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, -2.0, t.accent)
                .w(226.0)
                .h(80.0)
                .py(6.0)
                .px(10.0)
                .gap(8.0)
                .radius(14.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .clip_rounded(14.0)
                .hover(t.hover)
                .hover_fill(t.control_strong)
                .press(t.press)
                .on_press(move |state: &mut State| state.open_product(idx))
                .child(
                    el().key("recent-photo")
                        .size(56.0, 56.0)
                        .radius(10.0)
                        .clip_rounded(10.0)
                        .fill(t.control_strong)
                        .border_layout()
                        .child(home::image_el(photo, t)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(product.category.to_uppercase())
                                .font(theme::EYEBROW)
                                .color(t.accent_text)
                                .truncate(),
                        )
                        .child(
                            text(product.name)
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .wrap()
                                .max_lines(1),
                        )
                        .child(
                            text(format!("{price} · {}", product.business))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .truncate(),
                        ),
                ),
        ));
    }
    col()
        .key("recent-section")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .key("recent-header")
                .w_full()
                .center_y()
                .justify_between()
                .child(home::section_heading(
                    "HISTORIAL",
                    "Vistos recientemente",
                    t,
                ))
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(count_pill(count_label, t))
                        .child(interactive(
                            row()
                                .key("recent-clear")
                                .role("button")
                                .label("Limpiar vistos recientemente")
                                .focusable(true)
                                .press_on_return()
                                .focus_ring(2.0, 2.0, t.accent)
                                .h(28.0)
                                .px(12.0)
                                .radius(14.0)
                                .center_y()
                                .fill(t.control)
                                .border(1.0, t.panel_border)
                                .border_layout()
                                .hover(t.hover)
                                .hover_fill(t.control_strong)
                                .press(t.press)
                                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                                    state.recent.clear();
                                    toasts::push(
                                        state,
                                        tx,
                                        "Historial limpiado",
                                        toasts::ToastKind::Info,
                                    );
                                })
                                .child(
                                    text("Limpiar")
                                        .font(theme::TAB_LABEL)
                                        .color(t.text_secondary),
                                ),
                        )),
                ),
        )
        .child(strip)
}

/// "Vuelve a pedir" — products from the customer's real orders, newest order
/// first, one card per product (max 8). Hidden when there are no valid items.
pub fn reorder_section(s: &State, t: &Tokens) -> El {
    let mut items: Vec<usize> = Vec::new();
    for order in &s.orders {
        for item in &order.items {
            let idx = item.product_idx;
            if catalog::products().get(idx).is_some() && !items.contains(&idx) {
                items.push(idx);
                if items.len() == MAX_REORDER {
                    break;
                }
            }
        }
        if items.len() == MAX_REORDER {
            break;
        }
    }
    if items.is_empty() {
        return el().key("reorder-section").hidden(true);
    }

    let count_label = product_count_label(items.len());
    let mut strip = row().key("reorder-row").w_full().gap(10.0).scroll_x();
    for &idx in &items {
        let product = &catalog::products()[idx];
        let price = home::format_price(product.price);
        let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
        strip = strip.child(interactive(
            row()
                .key(format!("reorder-item-{idx}"))
                .role("button")
                .label(format!(
                    "Volver a pedir {} — {} — {}",
                    product.name, product.business, price
                ))
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, -2.0, t.accent)
                .w(REORDER_CARD_W)
                .h(REORDER_CARD_H)
                .py(6.0)
                .px(10.0)
                .gap(8.0)
                .radius(14.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .clip_rounded(14.0)
                .hover(t.hover)
                .hover_fill(t.control_strong)
                .press(t.press)
                .on_press(move |state: &mut State| state.open_product(idx))
                .child(
                    el().key("reorder-photo")
                        .size(REORDER_THUMB, REORDER_THUMB)
                        .radius(10.0)
                        .clip_rounded(10.0)
                        .fill(t.control_strong)
                        .border_layout()
                        .child(home::image_el(photo, t)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(product.business.to_uppercase())
                                .font(theme::EYEBROW)
                                .color(t.accent_text)
                                .truncate(),
                        )
                        .child(
                            text(product.name)
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .wrap()
                                .max_lines(1),
                        )
                        .child(text(price).font(theme::PRICE).color(t.text)),
                ),
        ));
    }
    col()
        .key("reorder-section")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .key("reorder-header")
                .w_full()
                .center_y()
                .justify_between()
                .child(home::section_heading("PEDIDOS", "Vuelve a pedir", t))
                .child(count_pill(count_label, t)),
        )
        .child(strip)
}
