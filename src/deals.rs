//! "Para ti" — personalized product picks for the Cliente home.
//!
//! Everything is derived from real session state: the categories of the
//! customer's favorites and the products in their placed orders. Without any
//! history yet, the two most stocked catalog categories stand in so the row is
//! never empty or invented.

use rune::{El, SurfaceFit, col, el, icon, row, text};

use crate::catalog;
use crate::home;
use crate::icons::BOLT_ICON;
use crate::shop::ProductView;
use crate::theme::{self, Tokens};
use crate::view::interactive;
use crate::State;

const PICK_CARD_W: f32 = 250.0;
const PICK_CARD_H: f32 = 84.0;
const PICK_THUMB: f32 = 56.0;
const MAX_PICKS: usize = 6;

/// Personalized "Para ti" section shown on the Cliente home.
pub fn picks_section(s: &State, t: &Tokens) -> El {
    // Affinity set: categories of favorite products and ordered products.
    let mut affinity: Vec<&'static str> = Vec::new();
    for idx in &s.favorites {
        if let Some(product) = catalog::PRODUCTS.get(*idx) {
            affinity.push(product.category);
        }
    }
    for order in &s.orders {
        for item in &order.items {
            if let Some(product) = catalog::PRODUCTS.get(item.product_idx) {
                affinity.push(product.category);
            }
        }
    }
    affinity.sort_unstable();
    affinity.dedup();
    let personalized = !affinity.is_empty();

    if !personalized {
        // Honest fallback with no history: the two largest catalog categories.
        for (name, _, _) in home::product_categories().into_iter().take(2) {
            if let Some(product) = catalog::PRODUCTS.iter().find(|p| p.category == name) {
                affinity.push(product.category);
            }
        }
    }

    // Score every product: affinity category +3, favorite +1, already in cart -2.
    // Keep all products; the top six by score win (ties keep catalog order).
    let mut scored: Vec<(usize, i32)> = catalog::PRODUCTS
        .iter()
        .enumerate()
        .map(|(idx, product)| {
            let mut score = 0;
            if affinity.contains(&product.category) {
                score += 3;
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

    let header_right = if personalized {
        row()
            .key("picks-meta")
            .center_y()
            .gap(8.0)
            .child(
                row()
                    .key("picks-personalized")
                    .h(22.0)
                    .px(9.0)
                    .radius(11.0)
                    .gap(4.0)
                    .center_y()
                    .fill(t.accent_soft)
                    .child(icon(&BOLT_ICON, 11.0).color(t.accent_text))
                    .child(
                        text("Personalizado")
                            .font(theme::CHIP_SUB)
                            .color(t.accent_text),
                    ),
            )
            .child(
                text("Según tus favoritos y pedidos")
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            )
    } else {
        row()
            .key("picks-meta")
            .center_y()
            .child(
                text("Lo más pedido del catálogo")
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            )
    };

    let header = row()
        .key("picks-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            col()
                .gap(1.0)
                .child(text("PARA TI").font(theme::EYEBROW).color(t.accent_text))
                .child(
                    text("Elegidos para tu barrio")
                        .font(theme::SECTION_TITLE)
                        .color(t.text),
                ),
        )
        .child(header_right);

    let mut strip = row().key("picks-row").w_full().gap(10.0).scroll_x();
    for (idx, _) in scored {
        strip = strip.child(pick_card(s, idx, t));
    }

    col()
        .key("picks-section")
        .w_full()
        .gap(10.0)
        .child(header)
        .child(strip)
}

fn pick_card(s: &State, idx: usize, t: &Tokens) -> El {
    let product = &catalog::PRODUCTS[idx];
    let price = home::format_price(product.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));

    let thumb = match photo {
        Some(image) => el()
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
        None => el()
            .key("pick-photo-skeleton")
            .size(PICK_THUMB, PICK_THUMB)
            .radius(10.0)
            .clip_rounded(10.0)
            .fill(t.control_strong),
    };

    interactive(
        row()
            .key(format!("pick-{idx}"))
            .role("button")
            .label(format!("{} — {} — {}", product.name, product.business, price))
            .focusable(true)
            .w(PICK_CARD_W)
            .h(PICK_CARD_H)
            .padding(10.0)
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
                state.product_view = Some(ProductView::new(idx));
            })
            .child(thumb)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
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
                                    .truncate(),
                            ),
                    ),
            ),
    )
}
