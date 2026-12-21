//! Home ("Inicio") — role-specific landing content.
//!
//! Three profiles are kept separate and never share content:
//! - Cliente: editorial marketplace home (hero with accent ambience, search,
//!   location modal, categories that actually have products, 68 products and 6
//!   businesses from the Cloudflare D1 snapshot, sorted by distance from the
//!   selected zone).
//! - Courier admin: operations monitoring landing.
//! - Negocio: merchant dashboard landing.
//!
//! Catalog data lives in `src/catalog.rs` (real D1 export, images bundled).

use rune::{
    Align, El, Icon, LoopSpec, ScrollSpec, SurfaceFit, col, el, icon, row, spacer, text,
    text_input,
};

use crate::catalog::{self, Business, Product};
use crate::icons::{
    ACTIVITY_ICON, CHEVRON_DOWN_ICON, HEART_ICON, LOCATE_ICON, MAP_PIN_ICON, SEARCH_ICON,
    STAR_ICON, STORE_ICON,
};
use crate::location;
use crate::shop::ProductView;
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};
use crate::{Role, State};

const CITY: &str = "Limón";

/// Role-specific home panel — Cliente, Courier admin and Negocio never share content.
pub fn home_panel(s: &State, t: &Tokens) -> El {
    match s.role {
        Role::Cliente => marketplace_home(s, t),
        Role::CourierAdmin => role_home(
            &ACTIVITY_ICON,
            "Monitoreo de couriers",
            "Sigue el estado de tu grupo de couriers, las entregas activas y las alertas del turno.",
            "El panel operativo se conecta al iniciar sesión.",
            t,
        ),
        Role::Negocio => role_home(
            &STORE_ICON,
            "Panel del negocio",
            "Ventas, pedidos, catálogo y clientes de tu negocio en un solo lugar.",
            "El panel del negocio se conecta al iniciar sesión.",
            t,
        ),
    }
}

fn marketplace_home(s: &State, t: &Tokens) -> El {
    let content = col()
        .key("home-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0)
        .child(hero(s, t))
        .child(top_row(s, t))
        .child(categories(s, t))
        .child(products(s, t))
        .child(businesses(s, t));

    panel_shell("panel-left", t).child(content)
}

fn role_home(glyph: &'static Icon, title: &str, body: &str, hint: &str, t: &Tokens) -> El {
    panel_shell("panel-left", t).child(
        col()
            .key("role-home")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .center()
            .gap(10.0)
            .child(icon(glyph, 36.0).color(t.accent))
            .child(
                text(title)
                    .font(theme::SECTION_TITLE)
                    .color(t.text)
                    .align(Align::Center),
            )
            .child(
                text(body)
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .max_w(380.0)
                    .wrap()
                    .align(Align::Center),
            )
            .child(
                text(hint)
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .align(Align::Center),
            ),
    )
}

fn image_el(img: Option<&rune::Image>, fallback: rune::Color) -> El {
    match img {
        Some(image) => el()
            .key("photo")
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => el().key("photo").w_full().h_full().fill(fallback),
    }
}

fn hero_photo(s: &State, t: &Tokens) -> El {
    image_el(s.photos.as_ref().map(|p| p.hero()), t.control_strong)
}

/// Editorial hero: asymmetric headline + brand photography, with an accent
/// wash, a slowly turning conic light and a staggered entrance sequence.
fn hero(s: &State, t: &Tokens) -> El {
    let glow = el()
        .key("hero-glow")
        .absolute(-0.12, -0.72)
        .size(400.0, 400.0)
        .radius(200.0)
        .radial_gradient(
            [0.42, 0.5],
            200.0,
            [
                (0.0, t.accent.alpha(0.42)),
                (0.55, t.accent.alpha(0.12)),
                (1.0, t.accent.alpha(0.0)),
            ],
        );

    let sheen = el()
        .key("hero-sheen")
        .absolute(-0.06, -0.4)
        .size(260.0, 260.0)
        .radius(130.0)
        .conic_gradient(
            [0.5, 0.5],
            0.0,
            [
                (0.0, t.accent.alpha(0.0)),
                (0.22, t.accent.alpha(0.18)),
                (0.42, t.accent.alpha(0.0)),
                (0.75, t.accent.alpha(0.10)),
                (1.0, t.accent.alpha(0.0)),
            ],
        )
        .looping(LoopSpec::rotation(12.0));

    let wash = el()
        .key("hero-wash")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            2.35,
            [
                (0.0, t.accent.alpha(0.18)),
                (0.45, t.panel),
                (1.0, t.panel),
            ],
        );

    let copy = col()
        .key("hero-copy")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(22.0)
        .gap(6.0)
        .justify_center()
        .child(
            row().center_y().gap(8.0).child(
                row()
                    .h(22.0)
                    .px(9.0)
                    .radius(11.0)
                    .gap(5.0)
                    .center_y()
                    .fill(t.accent_soft)
                    .child(
                        el().key("dot").size(6.0, 6.0).radius(3.0).fill(t.accent),
                    )
                    .child(
                        text("LUMON · LIMÓN")
                            .font(theme::EYEBROW)
                            .color(t.accent_text),
                    ),
            ),
        )
        .child(
            text("Lo bueno,\na la vuelta.")
                .font(theme::DISPLAY)
                .color(t.text)
                .wrap(),
        )
        .child(
            text(format!(
                "{} productos reales de {} negocios locales, a un toque.",
                catalog::PRODUCTS.len(),
                catalog::BUSINESSES.len()
            ))
            .font(theme::BODY)
            .color(t.text_secondary)
            .max_w(330.0)
            .wrap(),
        )
        .child(
            row().gap(6.0).center_y()
                .child(
                    row().h(24.0).px(9.0).radius(12.0).center_y().gap(5.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border).border_layout()
                        .child(icon(&LOCATE_ICON, 12.0).color(t.accent_text))
                        .child(text("Delivery express").font(theme::CHIP_SUB).color(t.text)),
                )
                .child(
                    row().h(24.0).px(9.0).radius(12.0).center_y().gap(5.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border).border_layout()
                        .child(text("Recoger en local").font(theme::CHIP_SUB).color(t.text)),
                ),
        );

    row()
        .key("home-hero")
        .w_full()
        .h(216.0)
        .radius(18.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(18.0)
        .child(wash)
        .child(glow)
        .child(sheen)
        .child(copy)
        .child(
            el().key("hero-photo")
                .w_frac(0.40)
                .h_full()
                .child(hero_photo(s, t)),
        )
}

fn top_row(s: &State, t: &Tokens) -> El {
    let zone = &location::ZONES[s.zone.min(location::ZONES.len() - 1)];
    let search = row()
        .key("home-search")
        .grow(1.0)
        .min_w(180.0)
        .h(46.0)
        .radius(23.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .px(15.0)
        .gap(10.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 17.0).color(t.text_secondary))
        .child(
            text_input(&s.search, theme::BODY)
                .key("home-search-input")
                .label("Buscar productos o negocios")
                .placeholder("Busca productos o negocios…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.search),
        );

    let location_pill = interactive(
        row().key("home-location")
            .role("button")
            .label(format!("Cambiar ubicación, actual: {}", zone.name))
            .focusable(true)
            .h(46.0)
            .px(12.0)
            .gap(8.0)
            .radius(23.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.location_modal = true)
            .child(
                el().size(30.0, 30.0)
                    .radius(15.0)
                    .fill(t.accent_soft)
                    .center()
                    .child(icon(&MAP_PIN_ICON, 15.0).color(t.accent_text)),
            )
            .child(
                col().gap(0.0)
                    .child(text("Ubicación").font(theme::CHIP_SUB).color(t.text_secondary))
                    .child(text(zone.name).font(theme::CHIP_TITLE).color(t.text)),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 14.0).color(t.text_secondary)),
    );

    row()
        .key("home-top")
        .w_full()
        .gap(10.0)
        .center_y()
        .child(search)
        .child(location_pill)
}

/// Categories derived from the real catalog: only categories that actually have
/// products are shown (zero-product sectors stay hidden). Ordered by product count.
pub(crate) fn product_categories() -> Vec<(String, usize, usize)> {
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    for (idx, product) in catalog::PRODUCTS.iter().enumerate() {
        let name = product.category;
        if name.trim().is_empty() {
            continue;
        }
        if let Some(slot) = out.iter_mut().find(|(n, _, _)| n == name) {
            slot.1 += 1;
        } else {
            out.push((name.to_string(), 1, idx));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

fn selected_category(s: &State) -> Option<String> {
    if s.category == 0 {
        None
    } else {
        product_categories()
            .get(s.category - 1)
            .map(|(name, _, _)| name.clone())
    }
}

fn categories(s: &State, t: &Tokens) -> El {
    let listed = product_categories();
    let all_active = s.category == 0;

    let all_pill = interactive(
        row().key("cat-all")
            .role("button")
            .label("Todos")
            .checked(all_active)
            .focusable(true)
            .h(32.0)
            .px(14.0)
            .radius(16.0)
            .center_y()
            .fill(if all_active { t.accent } else { t.control })
            .border(1.0, if all_active { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.category = 0;
                state.business_filter = None;
            })
            .child(
                text("Todos")
                    .font(theme::TAB_LABEL)
                    .color(if all_active { t.on_accent } else { t.text_secondary }),
            ),
    );
    let hint = format!("{} categorías", listed.len());
    let header = row()
        .key("category-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(text("Categorías").font(theme::SECTION_TITLE).color(t.text))
        .child(
            row().center_y().gap(10.0)
                .child(text(hint).font(theme::CAPTION).color(t.text_secondary))
                .child(all_pill),
        );

    let mut grid = row().key("categories").w_full().flex_wrap().gap(8.0);
    for (idx, (name, count, first_idx)) in listed.iter().enumerate() {
        let selected = s.category == idx + 1;
        let fg = if selected { t.on_accent } else { t.text };
        let sub = if selected {
            t.on_accent.alpha(0.78)
        } else {
            t.text_secondary
        };
        let thumb = image_el(
            s.photos.as_ref().and_then(|p| p.product(*first_idx)),
            t.control_strong,
        );
        let count_label = match count {
            1 => "1 producto".to_string(),
            n => format!("{n} productos"),
        };
        grid = grid.child(interactive(
            row().key(format!("cat-{}", idx + 1))
                .role("button")
                .label(format!("{name}, {count_label}"))
                .checked(selected)
                .focusable(true)
                .w(188.0)
                .h(84.0)
                .padding(10.0)
                .gap(9.0)
                .radius(14.0)
                .center_y()
                .fill(if selected { t.accent } else { t.control })
                .border(1.0, if selected { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .hover_fill(if selected { t.accent_hover } else { t.control_strong })
                .on_press(move |state: &mut State| {
                    state.category = idx + 1;
                    state.business_filter = None;
                })
                .child(
                    el().key("thumb")
                        .size(40.0, 40.0)
                        .radius(11.0)
                        .clip_rounded(11.0)
                        .fill(t.control_strong)
                        .child(thumb),
                )
                .child(
                    col().grow(1.0).min_w(0.0).gap(2.0)
                        .child(
                            text(name.clone())
                                .font(theme::TAB_LABEL)
                                .color(fg)
                                .wrap()
                                .max_lines(2),
                        )
                        .child(text(count_label).font(theme::CHIP_SUB).color(sub)),
                ),
        ));
    }

    col()
        .key("category-section")
        .w_full()
        .gap(10.0)
        .child(header)
        .child(grid)
}

fn products(s: &State, t: &Tokens) -> El {
    let query = s.search.text.trim().to_lowercase();
    let category = selected_category(s);
    let business_filter = s
        .business_filter
        .and_then(|idx| catalog::BUSINESSES.get(idx).map(|b| b.name));

    let visible: Vec<(usize, &Product)> = catalog::PRODUCTS
        .iter()
        .enumerate()
        .filter(|(_, p)| category.as_deref().is_none_or(|name| p.category == name))
        .filter(|(_, p)| business_filter.is_none_or(|name| p.business == name))
        .filter(|(_, p)| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.business.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
        })
        .collect();

    let count = match visible.len() {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };

    let mut header_right = row().key("products-meta").center_y().gap(8.0);
    if let Some(name) = business_filter {
        header_right = header_right.child(interactive(
            row().key("clear-business-filter")
                .role("button")
                .label(format!("Quitar filtro de {name}"))
                .focusable(true)
                .h(26.0)
                .px(10.0)
                .gap(6.0)
                .radius(13.0)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| state.business_filter = None)
                .child(
                    text(format!("Solo {name}"))
                        .font(theme::CHIP_SUB)
                        .color(t.accent_text)
                        .truncate(),
                ),
        ));
    }
    header_right = header_right.child(text(count).font(theme::CAPTION).color(t.text_secondary));

    let header = row()
        .key("products-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(text("Productos").font(theme::SECTION_TITLE).color(t.text))
        .child(header_right);

    let body = if visible.is_empty() {
        empty_state(
            "Sin productos con estos filtros",
            "Prueba con otra categoría, negocio o término de búsqueda.",
            t,
        )
    } else {
        let mut grid = row().key("product-grid").w_full().flex_wrap().gap(10.0);
        for (idx, product) in visible {
            grid = grid.child(product_card(s, idx, product, t));
        }
        grid
    };

    col().key("products").w_full().gap(10.0).child(header).child(body)
}

fn product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    let price = format_price(p.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let favorite = s.favorites.contains(&idx);
    let mut card = interactive(
        col().key(format!("product-{idx}"))
            .role("button")
            .label(format!("{} — {} — {}", p.name, p.business, price))
            .focusable(true)
            .w(212.0)
            .h(240.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .on_press(move |state: &mut State| {
                state.product_view = Some(ProductView::new(idx));
            })
            .child(
                el().key("product-photo")
                    .w_full()
                    .h(124.0)
                    .child(image_el(photo, t.control_strong)),
            )
            .child(
                col().w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(10.0)
                    .gap(3.0)
                    .child(
                        text(p.name)
                            .font(theme::CARD_TITLE)
                            .color(t.text)
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        text(p.business)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate(),
                    )
                    .child(spacer())
                    .child(
                        row().w_full()
                            .center_y()
                            .justify_between()
                            .gap(6.0)
                            .child(text(price).font(theme::PRICE).color(t.text))
                            .child(
                                text(p.category)
                                    .font(theme::CHIP_SUB)
                                    .color(t.text_secondary)
                                    .truncate(),
                            ),
                    ),
            ),
    );
    if favorite {
        card = card.child(
            el().key("fav-mark")
                .absolute(8.0, 8.0)
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .center()
                .child(icon(&HEART_ICON, 12.0).color(t.danger)),
        );
    }
    card
}

fn businesses(s: &State, t: &Tokens) -> El {
    let query = s.search.text.trim().to_lowercase();
    let category = selected_category(s);
    let zone = &location::ZONES[s.zone.min(location::ZONES.len() - 1)];

    let mut visible: Vec<(usize, &Business, f32)> = catalog::BUSINESSES
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            category.as_deref().is_none_or(|name| {
                catalog::PRODUCTS
                    .iter()
                    .any(|p| p.business == b.name && p.category == name)
            })
        })
        .filter(|(_, b)| {
            query.is_empty()
                || b.name.to_lowercase().contains(&query)
                || b.category.to_lowercase().contains(&query)
        })
        .map(|(idx, b)| {
            let km = location::distance_km(zone.lat, zone.lng, b.lat, b.lng);
            (idx, b, km)
        })
        .collect();
    visible.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    let count = match visible.len() {
        1 => "1 negocio".to_string(),
        n => format!("{n} negocios"),
    };

    let body = if visible.is_empty() {
        empty_state(
            "Sin negocios en esta categoría",
            "Prueba con otra categoría o término de búsqueda.",
            t,
        )
    } else {
        let mut grid = row().key("business-grid").w_full().flex_wrap().gap(10.0);
        for (idx, business, km) in visible {
            grid = grid.child(business_card(s, idx, business, km, t));
        }
        grid
    };

    col()
        .key("businesses")
        .w_full()
        .gap(10.0)
        .child(section_header("Negocios cerca de ti", &count, t))
        .child(body)
}

fn business_card(s: &State, idx: usize, b: &Business, km: f32, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let active = s.business_filter == Some(idx);
    let dist = format!("{km:.1} km").replace('.', ",");
    let meta = format!("{} · {} min · {dist}", b.category, b.prep_minutes);
    let rating = format_rating(b.rating, b.rating_count);
    let mut card = interactive(
        col().key(format!("business-{idx}"))
            .role("button")
            .label(format!("Ver productos de {}", b.name))
            .checked(active)
            .focusable(true)
            .w(252.0)
            .radius(14.0)
            .fill(if active { t.control_strong } else { t.control })
            .border(1.0, if active { t.accent } else { t.panel_border })
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .on_press(move |state: &mut State| {
                state.business_filter = if state.business_filter == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
            })
            .child(
                el().key("business-photo")
                    .w_full()
                    .h(110.0)
                    .child(image_el(photo, t.control_strong)),
            )
            .child(
                col().w_full()
                    .padding(12.0)
                    .gap(6.0)
                    .child(
                        row().w_full().center_y().justify_between().gap(6.0)
                            .child(text(b.name).font(theme::CARD_TITLE).color(t.text).truncate())
                            .child(
                                row().gap(3.0).center_y()
                                    .child(icon(&STAR_ICON, 11.0).color(t.warning))
                                    .child(text(rating).font(theme::CHIP_SUB).color(t.text_secondary)),
                            ),
                    )
                    .child(
                        text(meta)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate(),
                    )
                    .child(
                        text(if b.address.trim().is_empty() { b.city } else { b.address })
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary)
                            .truncate(),
                    ),
            ),
    );
    if active {
        card = card.child(
            el().key("biz-active-mark")
                .absolute(8.0, 8.0)
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .center_y()
                .fill(t.accent)
                .child(text("Filtrando").font(theme::CHIP_SUB).color(t.on_accent)),
        );
    }
    card
}

/// Favoritos panel (Cliente): products hearted from the product window.
pub fn favorites_panel(s: &State, t: &Tokens) -> El {
    let favs: Vec<(usize, &Product)> = s
        .favorites
        .iter()
        .filter_map(|idx| catalog::PRODUCTS.get(*idx).map(|p| (*idx, p)))
        .collect();
    let count = match favs.len() {
        1 => "1 favorito".to_string(),
        n => format!("{n} favoritos"),
    };
    let mut list = col()
        .key("favorites-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(12.0)
        .child(
            row().key("favorites-head").w_full().center_y().justify_between()
                .child(row().center_y().gap(8.0)
                    .child(icon(&HEART_ICON, 18.0).color(t.danger))
                    .child(text("Favoritos").font(theme::SECTION_TITLE).color(t.text)))
                .child(text(count).font(theme::CAPTION).color(t.text_secondary)),
        );
    if favs.is_empty() {
        list = list.child(
            col().key("favorites-empty").w_full().py(28.0).center().gap(8.0)
                .child(icon(&HEART_ICON, 34.0).color(t.text_secondary))
                .child(text("Sin favoritos todavía").font(theme::PANEL_TITLE).color(t.text))
                .child(
                    text("Toca el corazón en la ventana de un producto para guardarlo aquí.")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .align(Align::Center),
                ),
        );
    } else {
        let mut grid = row().key("favorites-grid").w_full().flex_wrap().gap(10.0);
        for (idx, product) in favs {
            grid = grid.child(product_card(s, idx, product, t));
        }
        list = list.child(grid);
    }
    panel_shell("panel-left", t).child(list)
}

fn empty_state(title: &str, body: &str, t: &Tokens) -> El {
    col()
        .key("empty-state")
        .w_full()
        .py(20.0)
        .center()
        .gap(6.0)
        .child(text(title).font(theme::PANEL_TITLE).color(t.text))
        .child(
            text(body)
                .font(theme::BODY)
                .color(t.text_secondary)
                .align(Align::Center),
        )
}

fn section_header(title: &str, hint: &str, t: &Tokens) -> El {
    row()
        .key(format!("section-{title}"))
        .w_full()
        .center_y()
        .justify_between()
        .child(text(title).font(theme::SECTION_TITLE).color(t.text))
        .child(text(hint).font(theme::CAPTION).color(t.text_secondary))
}

/// CRC has no cents in this catalog: D1 stores whole colones in `price_minor`.
pub(crate) fn format_price(price: i64) -> String {
    let digits = price.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("₡{out}")
}

fn format_rating(avg: f32, count: u32) -> String {
    if count == 0 {
        "Nuevo".to_string()
    } else {
        let star = format!("{avg:.1}").replace('.', ",");
        match count {
            1 => format!("{star} (1)"),
            n => format!("{star} ({n})"),
        }
    }
}
