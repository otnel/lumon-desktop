//! "Para ti" — personalized product picks for the Cliente home.
//!
//! Everything is derived from real session state: the categories of the
//! customer's favorites and the products in their placed orders. Remaining
//! slots fall back to the two most stocked catalog categories, weighted below
//! real history, so the row is never empty or invented.

use rune::{El, SurfaceFit, col, el, row, text};

use crate::State;
use crate::catalog;
use crate::home;
use crate::theme::{self, Tokens};
use crate::toasts;
use crate::view::interactive;

const PICK_CARD_W: f32 = 250.0;
const PICK_CARD_H: f32 = 104.0;
const PICK_THUMB: f32 = 56.0;
const MAX_PICKS: usize = 6;
const REORDER_CARD_W: f32 = 226.0;
const REORDER_CARD_H: f32 = 80.0;
const REORDER_THUMB: f32 = 56.0;
const MAX_REORDER: usize = 8;

/// Quiet count caption next to a section title.
fn count_pill(label: String, t: &Tokens) -> El {
    crate::ui::count_text(label, t)
}

fn product_count_label(count: usize) -> String {
    match count {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    }
}

fn ranked_picks(s: &State, affinity: &[String]) -> Vec<(usize, i32)> {
    // Within a category all ordinary items have equal weight. Only its
    // first six can win a tie. Score favorites, cart items and server
    // recommendations separately, all resolved through stable product ids.
    let favorites = s.favorite_indices();
    let mut special = std::collections::HashMap::<usize, i32>::new();
    for &idx in &favorites {
        special.insert(idx, 1);
    }
    for item in &s.cart {
        let Some(idx) = item.resolved_index() else {
            continue;
        };
        special.insert(idx, i32::from(favorites.contains(&idx)) - 2);
    }
    for id in &s.cloud.recommendations {
        if let Some(idx) = catalog::product_index_by_id(id) {
            special.entry(idx).and_modify(|score| *score += 1).or_insert(1);
        }
    }
    let mut scored = Vec::new();
    for (pos, category) in crate::index::categories().iter().enumerate() {
        let base = if affinity.binary_search(&category.name).is_ok() {
            3
        } else {
            i32::from(pos < 2)
        };
        let mut ordinary = 0;
        for &idx in crate::index::category_products(pos + 1).iter() {
            if !special.contains_key(&idx) {
                scored.push((idx, base));
                ordinary += 1;
                if ordinary == MAX_PICKS {
                    break;
                }
            }
        }
    }
    let categories = crate::index::categories();
    let fallback = categories.iter().take(2);
    for (idx, adjustment) in special {
        if let Some(product) = catalog::products().get(idx) {
            let base = if affinity.binary_search(&product.category).is_ok() {
                3
            } else {
                i32::from(fallback.clone().any(|c| c.name == product.category))
            };
            scored.push((idx, base + adjustment));
        }
    }
    let rank = |a: &(usize, i32), b: &(usize, i32)| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0));
    if scored.len() > MAX_PICKS {
        scored.select_nth_unstable_by(MAX_PICKS, rank);
        scored.truncate(MAX_PICKS);
    }
    scored.sort_by(rank);
    scored
}

#[test]
fn indexed_picks_match_full_ranking() {
    let mut state = State::default();
    crate::apply_scene("cart", &mut state);
    let categories = crate::index::categories();
    let products = catalog::products();
    for favorites in [vec![], vec![0, 42, products.len() - 1], (0..30).collect()] {
        state.favorites = favorites;
        let favorite_indices = state.favorite_indices();
        let mut affinity: Vec<_> = favorite_indices
            .iter()
            .map(|&i| products[i].category.clone())
            .collect();
        affinity.sort_unstable();
        let mut full: Vec<_> = products
            .iter()
            .enumerate()
            .map(|(i, product)| {
                let base = if affinity.contains(&product.category) {
                    3
                } else {
                    i32::from(
                        categories
                            .iter()
                            .take(2)
                            .any(|c| c.name == product.category),
                    )
                };
                let score = base + i32::from(favorite_indices.contains(&i))
                    - 2 * i32::from(state.cart.iter().any(|line| line.resolved_index() == Some(i)));
                (i, score)
            })
            .collect();
        full.sort_by_key(|&(i, score)| (-score, i));
        full.truncate(MAX_PICKS);
        assert_eq!(ranked_picks(&state, &affinity), full);
    }
}

#[test]
fn picks_resolve_favorite_and_recommendation_product_ids() {
    use crate::catalog::{
        RemoteBusinessInput, RemoteProductInput, clear_live, set_live,
    };
    set_live(
        vec![RemoteBusinessInput {
            id: "biz-deals".into(),
            name: "Deals".into(),
            city: "Limon".into(),
            category: "Comercios".into(),
            prep_minutes: 15,
            rating: 4.0,
            rating_count: 2,
            address: "Limon".into(),
            lat: 9.99,
            lng: -83.03,
            image_url: None,
            is_open: Some(true),
        }],
        vec![
            RemoteProductInput {
                id: "prod-a".into(),
                business_id: "biz-deals".into(),
                name: "Producto A".into(),
                description: String::new(),
                price: 1000,
                business: "Deals".into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            },
            RemoteProductInput {
                id: "prod-b".into(),
                business_id: "biz-deals".into(),
                name: "Producto B".into(),
                description: String::new(),
                price: 1200,
                business: "Deals".into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            },
            RemoteProductInput {
                id: "prod-c".into(),
                business_id: "biz-deals".into(),
                name: "Producto C".into(),
                description: String::new(),
                price: 1400,
                business: "Deals".into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            },
        ],
    );
    let mut state = State::default();
    state.favorite_ids = vec!["prod-b".into()];
    state.cloud.recommendations = vec!["prod-c".into()];
    assert!(state.is_favorite(1));
    assert_eq!(state.favorite_indices(), vec![1]);
    let scored = ranked_picks(&state, &[]);
    let b = scored.iter().position(|(idx, _)| *idx == 1);
    let c = scored.iter().position(|(idx, _)| *idx == 2);
    assert!(b.is_some(), "favorite id resolved in picks");
    assert!(c.is_some(), "recommended id resolved in picks");
    assert!(b < c, "favorite keeps its boost over a plain recommendation");
    clear_live();
}

fn offer_business_idx(s: &State, offer: &crate::cloud::DiscoveryOffer) -> Option<usize> {
    if let Some(idx) = offer.business_idx {
        return Some(idx);
    }
    let businesses = catalog::businesses();
    if !offer.business_id.is_empty()
        && let Some(idx) = (0..businesses.len())
            .find(|&i| catalog::remote_business(i).as_deref() == Some(offer.business_id.as_str()))
    {
        return Some(idx);
    }
    if offer.business_name.is_empty() {
        return None;
    }
    (0..businesses.len()).find(|&i| businesses[i].name == offer.business_name)
}

fn offer_money(value: i64, currency: &str) -> String {
    match currency {
        "CRC" => home::format_price(value / 100),
        other if other.is_empty() => home::format_price(value / 100),
        other => format!("{:.2} {other}", value as f64 / 100.0),
    }
}

fn offer_discount_label(offer: &crate::cloud::DiscoveryOffer) -> String {
    match offer.kind.as_str() {
        "PERCENT" => format!("{}% de descuento", offer.value),
        "FIXED" => format!("{} de descuento", offer_money(offer.value, &offer.currency)),
        "FREE_DELIVERY" => "Envío gratis".to_string(),
        _ => "Promoción".to_string(),
    }
}

fn offer_card(s: &State, pos: usize, offer: &crate::cloud::DiscoveryOffer, t: &Tokens) -> El {
    let biz_idx = offer_business_idx(s, offer);
    let photo = offer
        .image_url
        .as_deref()
        .and_then(|raw| crate::cloud::absolute_media_url(&s.cloud.base_url, raw))
        .and_then(|url| s.photos.as_ref().and_then(|photos| photos.remote(&url)));
    let thumb = match photo {
        Some(image) if image.size().is_some() => el()
            .key(format!("offer-photo-{pos}"))
            .w(96.0)
            .h(76.0)
            .radius(12.0)
            .clip_rounded(12.0)
            .fill(t.control_strong)
            .shrink()
            .child(
                el().key("offer-photo-img")
                    .w_full()
                    .h_full()
                    .pixels_fit(image.pixels(), SurfaceFit::Fill),
            ),
        _ => el()
            .key(format!("offer-photo-{pos}"))
            .w(96.0)
            .h(76.0)
            .radius(12.0)
            .fill(t.accent_soft)
            .shrink(),
    };
    let title = offer
        .description
        .clone()
        .filter(|text| !text.trim().is_empty())
        .unwrap_or_else(|| offer_discount_label(offer));
    let mut detail = offer.business_name.clone();
    if let Some(min) = offer.min_order_minor
        && min > 0
    {
        detail.push_str(&format!(" · mín. {}", offer_money(min, &offer.currency)));
    }
    let code = format!("Código {}", offer.code);
    interactive(
        row()
            .key(format!("offer-{}", offer.id))
            .role("button")
            .label(format!("{title} - {} - {code}", offer.business_name))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, -2.0, t.focus)
            .w(296.0)
            .h(108.0)
            .px(10.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(16.0)
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(16.0)
            .hover(t.hover)
            .hover_fill(t.panel_alt)
            .press(t.press)
            .on_press(move |state: &mut State| {
                if let Some(idx) = biz_idx {
                    state.open_storefront(idx);
                }
            })
            .child(thumb)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(title)
                            .font(theme::CARD_TITLE)
                            .color(t.text)
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        text(detail)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate(),
                    )
                    .child(text(code).font(theme::SMALL_BOLD).color(t.accent_text)),
            ),
    )
}

/// Promotion cards discovered for the current surface. Returns an inert node
/// until the cloud has populated real offers; callers guard with
/// `!s.cloud.discovery.offers.is_empty()`.
pub fn offer_section(s: &State, t: &Tokens, business_filter: Option<usize>) -> El {
    let visible: Vec<_> = s
        .cloud
        .discovery
        .offers
        .iter()
        .enumerate()
        .filter(|(_, offer)| {
            business_filter.is_none_or(|idx| offer_business_idx(s, offer) == Some(idx))
        })
        .collect();
    if visible.is_empty() {
        return el().key("offer-section");
    }
    let count_label = match visible.len() {
        1 => "1 promoción".to_string(),
        n => format!("{n} promociones"),
    };
    let mut strip = crate::ui::rail("offers-rail").gap(12.0);
    for (pos, offer) in visible {
        strip = strip.child(crate::ui::rail_item(offer_card(s, pos, offer, t)));
    }
    col()
        .key("offer-section")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(home::section_heading("", "Ofertas para ti", t))
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(crate::ui::rail_nav("offers-rail", t))
                        .child(count_pill(count_label, t)),
                ),
        )
        .child(strip)
}

/// Personalized "Para ti" section shown on the Cliente home.
pub fn picks_section(s: &State, t: &Tokens) -> El {
    // Affinity set: categories of favorite products and ordered products.
    let mut affinity: Vec<String> = Vec::new();
    let mut has_favorites = false;
    for idx in s.favorite_indices() {
        if let Some(product) = catalog::products().get(idx) {
            has_favorites = true;
            affinity.push(product.category.clone());
        }
    }
    let mut has_orders = false;
    for order in &s.orders {
        for item in &order.items {
            let Some(idx) = item.resolved_index() else {
                continue;
            };
            if let Some(product) = catalog::products().get(idx) {
                has_orders = true;
                affinity.push(product.category.clone());
            }
        }
    }
    affinity.sort_unstable();
    affinity.dedup();
    let personalized = has_favorites || has_orders;

    let scored = ranked_picks(s, &affinity);
    let picks_count = scored.len();
    let count_label = product_count_label(picks_count);

    let title = if personalized { "Para ti" } else { "Descubre productos" };
    let caption = if personalized {
        match (has_favorites, has_orders) {
            (true, true) => "Según tus favoritos y pedidos",
            (true, false) => "Según tus favoritos",
            _ => "Según tus pedidos",
        }
    } else {
        "Del catálogo completo."
    };
    let header_right = row()
        .key("picks-meta")
        .center_y()
        .gap(8.0)
        .child(text(caption).font(theme::CAPTION).color(t.text_secondary))
        .child(crate::ui::rail_nav("picks-row", t))
        .child(count_pill(count_label, t));

    let header = row()
        .key("picks-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(home::section_heading("", title, t))
        .child(header_right);

    let mut strip = crate::ui::rail("picks-row").gap(10.0);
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
            .fill(t.control_strong),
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
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.panel_alt)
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
                        text(product.name.clone())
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
                                text(product.business.clone())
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
    let mut strip = crate::ui::rail("recent-row").gap(10.0);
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
                        .child(home::image_el(photo.as_ref(), t)),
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
                            text(product.name.clone())
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .wrap()
                                .max_lines(1),
                        )
                        .child(
                            text(format!("{price} · {}", product.business))
                                .font(theme::CAPTION)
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
                .child(home::section_heading("", "Vistos recientemente", t))
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(crate::ui::rail_nav("recent-row", t))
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

#[test]
fn offer_section_renders_discovered_promotions_and_filters_by_business() {
    fn view(s: &State, _: &mut rune::Cx<State>) -> El {
        let t = theme::tokens(true, s.theme_style);
        offer_section(s, &t, None)
    }
    let mut state = State::default();
    state.cloud.discovery.offers.push(crate::cloud::DiscoveryOffer {
        id: "promo-1".into(),
        code: "BARRIO10".into(),
        kind: "PERCENT".into(),
        value: 10,
        currency: "CRC".into(),
        min_order_minor: Some(500_000),
        description: Some("10% en tu pedido".into()),
        business_id: String::new(),
        business_idx: Some(0),
        business_name: "Demo".into(),
        image_url: None,
    });
    let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::default());
    rt.frame(0.0);
    assert!(rt.find("offer-section").is_some());
    assert!(rt.find("offer-promo-1").is_some());
}

/// "Vuelve a pedir" - products from the customer's real orders, newest order
/// first, one card per product (max 8). Hidden when there are no valid items.
pub fn reorder_section(s: &State, t: &Tokens) -> El {
    let mut items: Vec<usize> = Vec::new();
    for order in &s.orders {
        for item in &order.items {
            let Some(idx) = item.resolved_index() else {
                continue;
            };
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
    let mut strip = crate::ui::rail("reorder-row").gap(10.0);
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
                        .child(home::image_el(photo.as_ref(), t)),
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
                            text(product.name.clone())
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
                .child(home::section_heading("", "Vuelve a pedir", t))
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(crate::ui::rail_nav("reorder-row", t))
                        .child(count_pill(count_label, t)),
                ),
        )
        .child(strip)
}
