//! Role-specific home panels — Negocio (merchant) and Courier admin.
//!
//! Both profiles are read-only operations consoles over the bundled catalog
//! snapshot and the session-local orders placed from the Cliente profile. No
//! invented stats: counts come from `catalog.rs` and `State::orders`, and
//! empty states are shown honestly when there is nothing yet.

use rune::{Align, El, Icon, LoopSpec, ScrollSpec, SurfaceFit, col, el, icon, row, text};

use crate::State;
use crate::catalog::{self, Business, Product};
use crate::home::format_price;
use crate::icons::{
    BANKNOTE_ICON, CHEVRON_RIGHT_ICON, CLOCK_ICON, CUSTOMERS_ICON, LOCATE_ICON,
    MAP_PIN_ICON, ORDERS_ICON, PRODUCTS_ICON, STAR_ICON, TAG_ICON, TRUCK_ICON,
};
use crate::location;
use crate::merchant::{self, MerchantProduct};
use crate::shop::{Fulfillment, PlacedOrder};
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

/// Order stages shown in the merchant timeline. Pickup orders swap the last two
/// labels for pickup-specific copy. Session orders stay "Confirmado" until a
/// backend tracks delivery stages.
const ORDER_STAGES: [&str; 4] = ["Confirmado", "Preparando", "En camino", "Entregado"];

fn image_el(img: Option<&rune::Image>, fallback: rune::Color) -> El {
    match img {
        Some(image) => el()
            .key("photo")
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => el()
            .key("photo-skeleton")
            .w_full()
            .h_full()
            .fill(fallback)
            .child(
                el().key("photo-shimmer")
                    .inert()
                    .absolute(0.0, 0.0)
                    .h_full()
                    .w(100.0)
                    .linear_gradient(
                        1.57,
                        [
                            (0.0, rune::Color::TRANSPARENT),
                            (0.5, rune::Color::WHITE.alpha(0.06)),
                            (1.0, rune::Color::TRANSPARENT),
                        ],
                    )
                    .looping(LoopSpec {
                        delay: 0.0,
                        ..LoopSpec::slide(1.6, [-100.0, 0.0], [320.0, 0.0])
                    }),
            ),
    }
}

/// Rating label with the Costa Rican decimal comma: `5,0`.
fn format_rating(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

fn selected_business(s: &State) -> usize {
    if s.account
        .as_ref()
        .is_some_and(|a| a.role == crate::Role::Negocio)
        && let Some(idx) = merchant::owned_business_index(s)
    {
        return idx;
    }
    s.negocio_business
        .min(catalog::businesses().len().saturating_sub(1))
}

/// Orders placed this session that contain at least one product of `business`.
fn business_orders<'a>(orders: &'a [PlacedOrder], business: &str) -> Vec<&'a PlacedOrder> {
    orders
        .iter()
        .filter(|order| {
            order.items.iter().any(|item| {
                catalog::products()
                    .get(item.product_idx)
                    .is_some_and(|p| p.business == business)
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Shared operations-console language
// ---------------------------------------------------------------------------

pub(crate) struct Kpi {
    pub(crate) key: &'static str,
    pub(crate) eyebrow: &'static str,
    pub(crate) value: String,
    pub(crate) delta: String,
    pub(crate) icon: &'static Icon,
}

/// Uniform grid of tonal KPI tiles; unused trailing columns collapse on
/// narrower panels so every tile keeps the same width.
pub(crate) fn kpi_row(key: &'static str, tiles: [Kpi; 4], t: &Tokens) -> El {
    let mut out = el().key(key).w_full().auto_fit_columns(230.0).gap(10.0);
    for tile in tiles {
        out = out.child(kpi_tile(tile, t));
    }
    out
}

/// KPI tile: eyebrow caption, accent icon chip, large stat and delta caption.
fn kpi_tile(kpi: Kpi, t: &Tokens) -> El {
    col()
        .key(kpi.key)
        .min_w(0.0)
        .padding(12.0)
        .gap(4.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(kpi.eyebrow)
                        .font(theme::EYEBROW)
                        .color(t.text_secondary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    row()
                        .key(format!("{}-chip", kpi.key))
                        .size(26.0, 26.0)
                        .radius(10.0)
                        .center()
                        .fill(t.accent_soft)
                        .child(icon(kpi.icon, 14.0).color(t.accent_text)),
                ),
        )
        .child(
            text(kpi.value)
                .font(theme::PRICE_LG)
                .color(t.text)
                .truncate(),
        )
        .child(
            text(kpi.delta)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .truncate(),
        )
}

/// Editorial section header: accent rule, uppercase eyebrow over the section
/// title, with a tonal count pill flush right.
pub(crate) fn section_header(
    key: &'static str,
    eyebrow: &'static str,
    title: &'static str,
    count: String,
    t: &Tokens,
) -> El {
    row()
        .key(key)
        .w_full()
        .center_y()
        .gap(10.0)
        .child(el().w(3.0).h(34.0).radius(1.5).fill(t.accent))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(eyebrow)
                        .font(theme::EYEBROW)
                        .color(t.accent_text)
                        .truncate(),
                )
                .child(
                    text(title)
                        .font(theme::SECTION_TITLE)
                        .color(t.text)
                        .truncate(),
                ),
        )
        .child(
            row()
                .key(format!("{key}-count"))
                .h(24.0)
                .px(10.0)
                .radius(12.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(text(count).font(theme::CHIP_SUB).color(t.text_secondary)),
        )
}

/// Honest empty state: tonal card with a muted icon, title, explanation and an
/// optional action.
pub(crate) fn empty_state(
    key: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    body: &'static str,
    action: Option<El>,
    t: &Tokens,
) -> El {
    let mut card = col()
        .key(key)
        .w_full()
        .px(16.0)
        .py(28.0)
        .center()
        .gap(6.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(icon(glyph, 30.0).color(t.text_secondary))
        .child(
            text(title)
                .font(theme::PANEL_TITLE)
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
        );
    if let Some(action) = action {
        card = card.child(action);
    }
    card
}

/// Empty-state action that switches to the Cliente profile so the user can
/// place a session order.
fn switch_to_cliente_action(key: &'static str, t: &Tokens) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label("Cambiar a Cliente")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(36.0)
            .px(14.0)
            .radius(18.0)
            .center_y()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .on_press(|state: &mut State| {
                if state.account.is_some() {
                    crate::auth::sign_out(state);
                } else {
                    state.set_role(crate::Role::Cliente);
                    state.selected = 1;
                }
            })
            .child(
                text("Cambiar a Cliente")
                    .font(theme::TAB_LABEL)
                    .color(t.text),
            ),
    )
}

/// Semantic status pill with a dot; used for session orders (`Confirmado`).
fn status_pill(label: &str, t: &Tokens) -> El {
    row()
        .h(22.0)
        .px(9.0)
        .radius(11.0)
        .gap(5.0)
        .center_y()
        .fill(t.success_soft)
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.success))
        .child(text(label).font(theme::CHIP_SUB).color(t.success))
}

/// Small tonal metadata pill with a leading icon (zone, payment method).
fn meta_pill(glyph: &'static Icon, label: &str, fg: rune::Color, t: &Tokens) -> El {
    row()
        .h(22.0)
        .px(8.0)
        .radius(11.0)
        .gap(5.0)
        .center_y()
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(icon(glyph, 12.0).color(fg))
        .child(text(label).font(theme::CHIP_SUB).color(fg))
}

// ---------------------------------------------------------------------------
// Negocio (merchant) panel
// ---------------------------------------------------------------------------

/// Negocio (merchant) home: business picker, banner, KPIs, catalog and orders.
pub fn negocio_panel(s: &State, t: &Tokens) -> El {
    let idx = selected_business(s);
    let business = &catalog::businesses()[idx];

    let products: Vec<(usize, &Product)> = catalog::products()
        .iter()
        .enumerate()
        .filter(|(_, p)| p.business == business.name)
        .collect();
    let local_products: Vec<&MerchantProduct> = s
        .merchant
        .products
        .iter()
        .filter(|p| p.business_idx == idx)
        .collect();

    let mut categories: Vec<String> = Vec::new();
    for (_, product) in &products {
        if !categories.iter().any(|c| c == product.category) {
            categories.push(product.category.to_string());
        }
    }
    for product in &local_products {
        if !categories.iter().any(|c| c == &product.category) {
            categories.push(product.category.clone());
        }
    }

    let orders = business_orders(&s.orders, business.name);
    let rating_count = match business.rating_count {
        0 => "Sin reseñas".to_string(),
        1 => "1 reseña".to_string(),
        n => format!("{n} reseñas"),
    };
    let rating_value = if business.rating_count == 0 {
        "Nuevo".to_string()
    } else {
        format_rating(business.rating)
    };

    let content = col()
        .key("negocio-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0)
        .child(business_pills(s, t))
        .child(business_banner(s, idx, business, t))
        .child(kpi_row(
            "biz-kpis",
            [
                Kpi {
                    key: "biz-kpi-products",
                    eyebrow: "PRODUCTOS",
                    value: (products.len() + local_products.len()).to_string(),
                    delta: if local_products.is_empty() {
                        "En el catálogo".to_string()
                    } else {
                        format!("{} locales", local_products.len())
                    },
                    icon: &PRODUCTS_ICON,
                },
                Kpi {
                    key: "biz-kpi-categories",
                    eyebrow: "CATEGORÍAS",
                    value: categories.len().to_string(),
                    delta: "En este negocio".to_string(),
                    icon: &TAG_ICON,
                },
                Kpi {
                    key: "biz-kpi-orders",
                    eyebrow: "PEDIDOS",
                    value: orders.len().to_string(),
                    delta: "En esta sesión".to_string(),
                    icon: &ORDERS_ICON,
                },
                Kpi {
                    key: "biz-kpi-rating",
                    eyebrow: "CALIFICACIÓN",
                    value: rating_value,
                    delta: rating_count,
                    icon: &STAR_ICON,
                },
            ],
            t,
        ))
        .child(catalog_section(s, idx, &products, t))
        .child(business_orders_section(&orders, business.name, t));

    panel_shell("panel-left", t).child(content)
}

/// Business picker as horizontal pills, each with a tiny 22 px photo thumb.
fn business_pills(s: &State, t: &Tokens) -> El {
    let selected = selected_business(s);
    let mut pills = row().key("biz-pills").w_full().flex_wrap().gap(8.0);
    let indices: Vec<usize> = if s.account.is_some() {
        merchant::owned_business_index(s).into_iter().collect()
    } else {
        (0..catalog::businesses().len()).collect()
    };
    for idx in indices {
        let business = &catalog::businesses()[idx];
        let active = selected == idx;
        let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
        let fallback = if active {
            t.on_accent.alpha(0.20)
        } else {
            t.control_strong
        };
        pills = pills.child(interactive(
            row()
                .key(format!("biz-pick-{idx}"))
                .role("button")
                .label(format!("{}, {}", business.name, business.category))
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(36.0)
                .pl(6.0)
                .pr(12.0)
                .gap(7.0)
                .radius(18.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .hover_fill(if active {
                    t.accent_hover
                } else {
                    t.control_strong
                })
                .on_press(move |state: &mut State| state.negocio_business = idx)
                .child(
                    el().key("thumb")
                        .size(22.0, 22.0)
                        .radius(7.0)
                        .clip_rounded(7.0)
                        .fill(fallback)
                        .child(image_el(photo, fallback)),
                )
                .child(
                    text(business.name)
                        .font(theme::TAB_LABEL)
                        .color(if active { t.on_accent } else { t.text })
                        .truncate()
                        .help_when_truncated(business.name),
                ),
        ));
    }
    pills
}

/// Hero banner: 130 px business photo with a dark bottom scrim, white name
/// overlay, accent category pill and an honest "Solo lectura" badge.
fn business_banner(s: &State, idx: usize, b: &Business, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let address = if b.address.trim().is_empty() {
        b.city
    } else {
        b.address
    };
    let meta = format!("{} · {} min · {}", b.city, b.prep_minutes, address);

    let scrim = el()
        .key("biz-banner-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, rune::Color::TRANSPARENT),
                (0.36, rune::Color::BLACK.alpha(0.0)),
                (1.0, rune::Color::BLACK.alpha(0.86)),
            ],
        );

    let overlay = col()
        .key("biz-banner-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(12.0)
        .gap(4.0)
        .justify_end()
        .child(
            row().center_y().child(
                row()
                    .h(22.0)
                    .px(8.0)
                    .radius(11.0)
                    .center_y()
                    .fill(t.accent)
                    .child(text(b.category).font(theme::SMALL_BOLD).color(t.on_accent)),
            ),
        )
        .child(
            text(b.name)
                .font(theme::SECTION_TITLE)
                .color(rune::Color::WHITE)
                .truncate(),
        )
        .child(
            text(meta.clone())
                .font(theme::CAPTION)
                .color(rune::Color::WHITE.alpha(0.86))
                .truncate()
                .help_when_truncated(meta),
        );

    let editable = row()
        .key("biz-banner-editable")
        .absolute(0.0, 0.0)
        .w_full()
        .padding(10.0)
        .justify_end()
        .child(
            row()
                .h(22.0)
                .px(9.0)
                .gap(5.0)
                .radius(11.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(icon(&PRODUCTS_ICON, 11.0).color(t.text))
                .child(
                    text("Catálogo editable")
                        .font(theme::CHIP_SUB)
                        .color(t.text),
                ),
        );

    col()
        .key("biz-banner")
        .w_full()
        .h(130.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(14.0)
        .child(
            el().key("biz-banner-photo")
                .w_full()
                .h_full()
                .child(image_el(photo, t.control_strong)),
        )
        .child(scrim)
        .child(overlay)
        .child(editable)
}

fn catalog_section(
    s: &State,
    business_idx: usize,
    products: &[(usize, &Product)],
    t: &Tokens,
) -> El {
    let local: Vec<&MerchantProduct> = s
        .merchant
        .products
        .iter()
        .filter(|p| p.business_idx == business_idx)
        .collect();
    let total = products.len() + local.len();
    let count = match total {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };

    let mut body = col().w_full().gap(10.0);
    if products.is_empty() && local.is_empty() {
        body = body.child(empty_state(
            "mcatalog-empty",
            &PRODUCTS_ICON,
            "Sin productos en el catálogo",
            "Agrega tu primer producto para publicarlo en este negocio.",
            None,
            t,
        ));
    } else {
        if !products.is_empty() {
            let mut list = el()
                .key("mcatalog-grid")
                .w_full()
                .auto_fit_columns(210.0)
                .gap(10.0);
            for (idx, product) in products {
                list = list.child(merchant_product_card(s, *idx, product, t));
            }
            body = body.child(list);
        }
        if !local.is_empty() {
            let mut local_list = col().key("mcatalog-local").w_full().gap(8.0);
            for product in local {
                local_list = local_list.child(merchant::local_product_row(product, t));
            }
            body = body.child(local_list);
        }
    }

    col()
        .key("mcatalog")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(section_header(
                    "mcatalog-header",
                    "PRODUCTOS",
                    "Tu catálogo",
                    count,
                    t,
                ))
                .child(merchant::add_button(
                    "merchant-add-product",
                    t,
                    business_idx,
                )),
        )
        .child(body)
}

/// Negocio -> Pedidos section.
pub fn negocio_orders_panel(s: &State, t: &Tokens) -> El {
    let idx = selected_business(s);
    let business = &catalog::businesses()[idx];
    let orders = business_orders(&s.orders, business.name);
    let content = col()
        .key("negocio-orders-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(business_pills(s, t))
        .child(business_orders_section(&orders, business.name, t));
    panel_shell("panel-left", t).child(content)
}

/// Negocio -> Productos section: editable catalog for the selected business.
pub fn negocio_catalog_panel(s: &State, t: &Tokens) -> El {
    let idx = selected_business(s);
    let business = &catalog::businesses()[idx];
    let products: Vec<(usize, &Product)> = catalog::products()
        .iter()
        .enumerate()
        .filter(|(_, p)| p.business == business.name)
        .collect();
    let local: Vec<&MerchantProduct> = s
        .merchant
        .products
        .iter()
        .filter(|p| p.business_idx == idx)
        .collect();

    let mut categories: Vec<String> = Vec::new();
    for (_, product) in &products {
        if !categories.iter().any(|c| c == product.category) {
            categories.push(product.category.to_string());
        }
    }
    for product in &local {
        if !categories.iter().any(|c| c == &product.category) {
            categories.push(product.category.clone());
        }
    }

    let mut category_chips = row().key("merchant-categories").w_full().flex_wrap().gap(8.0);
    for category in &categories {
        category_chips = category_chips.child(
            row()
                .h(26.0)
                .px(10.0)
                .radius(13.0)
                .center_y()
                .fill(t.control_strong)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(category.clone())
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    }

    let content = col()
        .key("merchant-catalog-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(business_pills(s, t))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text("CATÁLOGO")
                                .font(theme::EYEBROW)
                                .color(t.accent_text),
                        )
                        .child(
                            text(business.name.to_string())
                                .font(theme::SECTION_TITLE)
                                .color(t.text)
                                .truncate(),
                        ),
                )
                .child(merchant::add_button("merchant-add-product-page", t, idx)),
        )
        .child(category_chips)
        .child(
            text("Los productos locales se guardan en este dispositivo y se muestran en tu catálogo de Negocio. La publicación en el catálogo público del Cliente llegará con el backend.")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(catalog_section(s, idx, &products, t));
    panel_shell("panel-left", t).child(content)
}

/// Negocio -> Clientes section: honest session-level customer summary derived
/// only from orders placed in this session (no invented profiles).
pub fn negocio_customers_panel(s: &State, t: &Tokens) -> El {
    let idx = selected_business(s);
    let business = &catalog::businesses()[idx];
    let orders = business_orders(&s.orders, business.name);
    let mut units: i64 = 0;
    let mut revenue: i64 = 0;
    for order in &orders {
        for item in &order.items {
            if let Some(product) = catalog::products().get(item.product_idx)
                && product.business == business.name
            {
                units += item.qty as i64;
                revenue += item.unit_price * item.qty as i64;
            }
        }
    }
    let avg = if orders.is_empty() {
        0
    } else {
        revenue / orders.len() as i64
    };

    let body = if orders.is_empty() {
        empty_state(
            "mbiz-customers-empty",
            &CUSTOMERS_ICON,
            "Sin clientes aún",
            "Los pedidos de esta sesión alimentan este resumen. Los perfiles e historial de clientes llegarán cuando se conecte el backend.",
            Some(switch_to_cliente_action("mbiz-customers-empty-action", t)),
            t,
        )
    } else {
        let mut list = col().key("mbiz-customers-orders").w_full().gap(10.0);
        for order in &orders {
            list = list.child(business_order_card(order, business.name, t));
        }
        list
    };

    let content = col()
        .key("negocio-customers-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(business_pills(s, t))
        .child(kpi_row(
            "mbiz-customers-kpis",
            [
                Kpi {
                    key: "mbiz-kpi-orders",
                    eyebrow: "PEDIDOS",
                    value: orders.len().to_string(),
                    delta: "En esta sesión".to_string(),
                    icon: &ORDERS_ICON,
                },
                Kpi {
                    key: "mbiz-kpi-units",
                    eyebrow: "UNIDADES VENDIDAS",
                    value: units.to_string(),
                    delta: "Productos de este negocio".to_string(),
                    icon: &TAG_ICON,
                },
                Kpi {
                    key: "mbiz-kpi-revenue",
                    eyebrow: "INGRESOS",
                    value: format_price(revenue),
                    delta: "Pedidos del negocio".to_string(),
                    icon: &BANKNOTE_ICON,
                },
                Kpi {
                    key: "mbiz-kpi-avg",
                    eyebrow: "TICKET PROMEDIO",
                    value: format_price(avg),
                    delta: "Por pedido".to_string(),
                    icon: &STAR_ICON,
                },
            ],
            t,
        ))
        .child(section_header(
            "mbiz-customers-header",
            "CLIENTES",
            "Compras de clientes",
            match orders.len() {
                1 => "1 pedido".to_string(),
                n => format!("{n} pedidos"),
            },
            t,
        ))
        .child(
            text("Los perfiles de clientes, direcciones e historial llegarán con el backend. Este resumen solo usa pedidos reales de la sesión.")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(body);
    panel_shell("panel-left", t).child(content)
}

/// Compact catalog card: 56 px photo thumb, name, price pill and category.
fn merchant_product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    row()
        .key(format!("mprod-{idx}"))
        .min_w(0.0)
        .h(84.0)
        .padding(10.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().key("thumb")
                .size(56.0, 56.0)
                .radius(10.0)
                .clip_rounded(10.0)
                .fill(t.control_strong)
                .child(image_el(photo, t.control_strong)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(p.name)
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate()
                        .help_when_truncated(p.name),
                )
                .child(
                    row().child(
                        row()
                            .key("price-pill")
                            .h(22.0)
                            .px(8.0)
                            .radius(11.0)
                            .center_y()
                            .fill(t.control_strong)
                            .border(1.0, t.panel_border)
                            .border_layout()
                            .child(
                                text(format_price(p.price))
                                    .font(theme::NUMERIC)
                                    .color(t.text),
                            ),
                    ),
                )
                .child(
                    text(p.category)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        )
}

fn business_orders_section(orders: &[&PlacedOrder], business: &str, t: &Tokens) -> El {
    let count = match orders.len() {
        1 => "1 pedido".to_string(),
        n => format!("{n} pedidos"),
    };

    let body = if orders.is_empty() {
        empty_state(
            "mbiz-orders-empty",
            &ORDERS_ICON,
            "Sin pedidos aún",
            "Cuando hagas un pedido como Cliente aparecerá aquí durante esta sesión.",
            Some(switch_to_cliente_action("mbiz-orders-empty-action", t)),
            t,
        )
    } else {
        let mut list = col().key("mbiz-orders").w_full().gap(10.0);
        for order in orders {
            list = list.child(business_order_card(order, business, t));
        }
        list
    };

    col()
        .key("mbiz-orders-section")
        .w_full()
        .gap(8.0)
        .child(section_header(
            "mbiz-orders-header",
            "PEDIDOS",
            "Pedidos del negocio",
            count,
            t,
        ))
        .child(body)
}

/// Dots-and-segments progress timeline; stage 0 (Confirmado) is active for
/// every session order. Pickup orders use pickup-specific labels for the last
/// two stages, matching the tracking dialog.
fn order_timeline(number: &str, fulfillment: Fulfillment, t: &Tokens) -> El {
    let mut steps = row()
        .key(format!("mbiz-order-timeline-{number}"))
        .w_full()
        .center_y()
        .gap(6.0);
    for (idx, label) in ORDER_STAGES.iter().enumerate() {
        let stage = if idx == 2 && fulfillment == Fulfillment::Pickup {
            "Listo para retirar"
        } else if idx == 3 && fulfillment == Fulfillment::Pickup {
            "Retirado"
        } else {
            *label
        };
        let current = idx == 0;
        steps = steps.child(
            row()
                .center_y()
                .gap(5.0)
                .child(
                    el().key(format!("mbiz-order-dot-{number}-{idx}"))
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .fill(if current { t.accent } else { t.control_strong })
                        .border(1.0, if current { t.accent } else { t.panel_border }),
                )
                .child(text(stage).font(theme::CHIP_SUB).color(if current {
                    t.text
                } else {
                    t.text_secondary
                })),
        );
        if idx + 1 < ORDER_STAGES.len() {
            steps = steps.child(
                el().key(format!("mbiz-order-seg-{number}-{idx}"))
                    .grow(1.0)
                    .min_w(10.0)
                    .h(2.0)
                    .radius(1.0)
                    .fill(t.control_strong),
            );
        }
    }
    steps
}

fn business_order_card(order: &PlacedOrder, business: &str, t: &Tokens) -> El {
    let items: Vec<(u32, &Product, i64)> = order
        .items
        .iter()
        .filter_map(|item| {
            catalog::products()
                .get(item.product_idx)
                .filter(|p| p.business == business)
                .map(|p| (item.qty, p, item.unit_price * item.qty as i64))
        })
        .collect();
    let subtotal: i64 = items.iter().map(|(_, _, line)| *line).sum();

    let mut names = col().key("mbiz-order-names").gap(2.0);
    for (qty, product, _) in items.iter().take(3) {
        names = names.child(
            text(format!("{qty} × {}", product.name))
                .font(theme::BODY)
                .color(t.text)
                .truncate(),
        );
    }
    if items.len() > 3 {
        names = names.child(
            text(format!("+{} más", items.len() - 3))
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );
    }

    col()
        .key(format!("mbiz-order-{}", order.number))
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(order.number.clone())
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
                .child(status_pill("Confirmado", t)),
        )
        .child(order_timeline(&order.number, order.fulfillment, t))
        .child(names)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(format!(
                        "{} · {}",
                        order.fulfillment.label(),
                        order.payment.label()
                    ))
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(
                    text(format_price(subtotal))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        )
}

// ---------------------------------------------------------------------------
// Courier admin panel
// ---------------------------------------------------------------------------

/// Courier admin home: agency dashboard with KPIs and live fleet map.
pub fn courier_admin_panel(s: &State, t: &Tokens) -> El {
    crate::agency::dashboard_panel(s, t)
}

/// Courier admin -> Entregas section: express deliveries of the current
/// session with tracking access.
pub fn courier_deliveries_panel(s: &State, t: &Tokens) -> El {
    let deliveries: Vec<&PlacedOrder> = s
        .orders
        .iter()
        .filter(|order| order.fulfillment == Fulfillment::Delivery)
        .collect();
    // Session orders stay "Confirmado" until the Worker tracks delivery stages,
    // so every express delivery in the session is still in progress.
    let in_progress = deliveries.len();
    let total: i64 = deliveries.iter().map(|order| order.total).sum();
    let zone = &location::ZONES[s.zone.min(location::ZONES.len() - 1)];

    let content = col()
        .key("courier-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0)
        .child(kpi_row(
            "courier-kpis",
            [
                Kpi {
                    key: "courier-kpi-count",
                    eyebrow: "ENTREGAS EXPRESS",
                    value: deliveries.len().to_string(),
                    delta: "En esta sesión".to_string(),
                    icon: &TRUCK_ICON,
                },
                Kpi {
                    key: "courier-kpi-progress",
                    eyebrow: "EN CURSO",
                    value: in_progress.to_string(),
                    delta: "Confirmadas en la sesión".to_string(),
                    icon: &CLOCK_ICON,
                },
                Kpi {
                    key: "courier-kpi-zone",
                    eyebrow: "ZONA ACTUAL",
                    value: zone.name.to_string(),
                    delta: "Zona seleccionada".to_string(),
                    icon: &MAP_PIN_ICON,
                },
                Kpi {
                    key: "courier-kpi-total",
                    eyebrow: "VALOR TOTAL",
                    value: format_price(total),
                    delta: "En entregas listadas".to_string(),
                    icon: &BANKNOTE_ICON,
                },
            ],
            t,
        ))
        .child(express_section(
            &deliveries,
            zone.name,
            s.order_tracking.as_deref(),
            t,
        ));

    panel_shell("panel-left", t).child(content)
}

fn express_section(
    deliveries: &[&PlacedOrder],
    zone: &str,
    tracking: Option<&str>,
    t: &Tokens,
) -> El {
    let count = match deliveries.len() {
        1 => "1 entrega".to_string(),
        n => format!("{n} entregas"),
    };

    let body = if deliveries.is_empty() {
        empty_state(
            "deliveries-empty",
            &TRUCK_ICON,
            "Sin entregas express todavía",
            "Cuando hagas un pedido con delivery express como Cliente aparecerá aquí durante esta sesión.",
            Some(switch_to_cliente_action("deliveries-empty-action", t)),
            t,
        )
    } else {
        let mut list = col().key("deliveries-list").w_full().gap(10.0);
        for order in deliveries {
            let tracked = tracking == Some(order.number.as_str());
            list = list.child(delivery_card(order, zone, tracked, t));
        }
        list
    };

    col()
        .key("deliveries-section")
        .w_full()
        .gap(8.0)
        .child(section_header(
            "deliveries-header",
            "ENTREGAS",
            "Entregas express",
            count,
            t,
        ))
        .child(body)
}

fn delivery_card(order: &PlacedOrder, zone: &str, tracked: bool, t: &Tokens) -> El {
    let address = if order.address.trim().is_empty() {
        "Sin dirección registrada"
    } else {
        order.address.trim()
    };

    col()
        .key(format!("delivery-{}", order.number))
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(icon(&TRUCK_ICON, 15.0).color(t.text_secondary))
                        .child(
                            text(order.number.clone())
                                .font(theme::CARD_TITLE)
                                .color(t.text),
                        ),
                )
                .child(status_pill("Confirmado", t)),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(icon(&MAP_PIN_ICON, 14.0).color(t.text_secondary))
                .child(
                    text(address)
                        .font(theme::BODY)
                        .color(t.text)
                        .wrap()
                        .max_lines(2)
                        .help_when_truncated(address)
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .center_y()
                .gap(8.0)
                .child(meta_pill(&LOCATE_ICON, zone, t.text, t))
                .child(meta_pill(&BANKNOTE_ICON, order.payment.label(), t.text, t)),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .gap(1.0)
                        .child(text("TOTAL").font(theme::EYEBROW).color(t.text_secondary))
                        .child(
                            text(format_price(order.total))
                                .font(theme::PRICE_LG)
                                .color(t.text),
                        ),
                )
                .child(track_button(&order.number, tracked, t)),
        )
}

/// Quick action that opens the tracking view for this delivery.
fn track_button(number: &str, tracked: bool, t: &Tokens) -> El {
    let number = number.to_string();
    interactive(
        row()
            .key(format!("courier-track-{number}"))
            .role("button")
            .label(format!("Ver seguimiento de {number}"))
            .checked(tracked)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(34.0)
            .px(12.0)
            .gap(6.0)
            .radius(17.0)
            .center_y()
            .fill(if tracked { t.accent_soft } else { t.panel })
            .border(1.0, if tracked { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if tracked {
                t.accent_soft
            } else {
                t.control_strong
            })
            .press_fill(t.control_strong)
            .on_press(move |state: &mut State| {
                state.order_tracking = Some(number.clone());
            })
            .child(
                text("Ver seguimiento")
                    .font(theme::TAB_LABEL)
                    .color(if tracked { t.accent_text } else { t.text }),
            )
            .child(icon(&CHEVRON_RIGHT_ICON, 14.0).color(if tracked {
                t.accent_text
            } else {
                t.text_secondary
            })),
    )
}
