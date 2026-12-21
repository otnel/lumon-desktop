//! Role-specific home panels — Negocio (merchant) and Courier admin.
//!
//! Both profiles are read-only views over the bundled catalog snapshot and the
//! session-local orders placed from the Cliente profile. No invented stats:
//! counts come from `catalog.rs` and `State::orders`, and empty states are
//! shown honestly when there is nothing yet.

use rune::{Align, El, ScrollSpec, SurfaceFit, col, el, icon, row, text};

use crate::State;
use crate::catalog::{self, Business, Product};
use crate::home::format_price;
use crate::icons::{CUSTOMERS_ICON, STAR_ICON};
use crate::location;
use crate::shop::{Fulfillment, PlacedOrder};
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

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

/// Rating label with the Costa Rican decimal comma: `5,0`.
fn format_rating(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

fn selected_business(s: &State) -> usize {
    s.negocio_business.min(catalog::BUSINESSES.len() - 1)
}

/// Orders placed this session that contain at least one product of `business`.
fn business_orders<'a>(orders: &'a [PlacedOrder], business: &str) -> Vec<&'a PlacedOrder> {
    orders
        .iter()
        .filter(|order| {
            order.items.iter().any(|item| {
                catalog::PRODUCTS
                    .get(item.product_idx)
                    .is_some_and(|p| p.business == business)
            })
        })
        .collect()
}

fn confirmed_pill(t: &Tokens) -> El {
    row()
        .h(20.0)
        .px(8.0)
        .radius(10.0)
        .center_y()
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text("Confirmado").font(theme::CHIP_SUB).color(t.text))
}

/// Four tonal KPI cards in a single row: big number (PRICE_LG) + caption.
fn kpi_row(key: &'static str, cards: [(&'static str, String, &'static str); 4], t: &Tokens) -> El {
    let mut out = row().key(key).w_full().gap(10.0);
    for (card_key, value, label) in cards {
        out = out.child(
            col()
                .key(card_key)
                .grow(1.0)
                .min_w(0.0)
                .padding(12.0)
                .gap(2.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(text(value).font(theme::PRICE_LG).color(t.text).truncate())
                .child(
                    text(label)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        );
    }
    out
}

/// Negocio (merchant) home: business picker, banner, KPIs, catalog and orders.
pub fn negocio_panel(s: &State, t: &Tokens) -> El {
    let idx = selected_business(s);
    let business = &catalog::BUSINESSES[idx];

    let products: Vec<(usize, &Product)> = catalog::PRODUCTS
        .iter()
        .enumerate()
        .filter(|(_, p)| p.business == business.name)
        .collect();

    let mut categories: Vec<&str> = Vec::new();
    for (_, product) in &products {
        if !categories.contains(&product.category) {
            categories.push(product.category);
        }
    }

    let orders = business_orders(&s.orders, business.name);

    let content = col()
        .key("negocio-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(business_pills(s, t))
        .child(business_banner(s, idx, business, t))
        .child(kpi_row(
            "biz-kpis",
            [
                ("biz-kpi-products", products.len().to_string(), "Productos"),
                (
                    "biz-kpi-categories",
                    categories.len().to_string(),
                    "Categorías",
                ),
                ("biz-kpi-orders", orders.len().to_string(), "Pedidos"),
                ("biz-kpi-rating", format_rating(business.rating), "Rating"),
            ],
            t,
        ))
        .child(catalog_section(s, &products, t))
        .child(business_orders_section(&orders, business.name, t));

    panel_shell("panel-left", t).child(content)
}

fn business_pills(s: &State, t: &Tokens) -> El {
    let selected = selected_business(s);
    let mut pills = row().key("biz-pills").w_full().flex_wrap().gap(8.0);
    for (idx, business) in catalog::BUSINESSES.iter().enumerate() {
        let active = selected == idx;
        pills = pills.child(interactive(
            row()
                .key(format!("biz-pick-{idx}"))
                .role("button")
                .label(business.name)
                .checked(active)
                .focusable(true)
                .h(32.0)
                .px(14.0)
                .radius(16.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.negocio_business = idx)
                .child(text(business.name).font(theme::TAB_LABEL).color(if active {
                    t.on_accent
                } else {
                    t.text_secondary
                })),
        ));
    }
    pills
}

fn business_banner(s: &State, idx: usize, b: &Business, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let caption = format!("{} · {} · {} min", b.category, b.city, b.prep_minutes);
    let rating = format!("{} ({})", format_rating(b.rating), b.rating_count);
    let address = if b.address.trim().is_empty() {
        b.city
    } else {
        b.address
    };

    col()
        .key("biz-banner")
        .w_full()
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(14.0)
        .child(
            el().key("biz-banner-photo")
                .w_full()
                .h(120.0)
                .child(image_el(photo, t.control_strong)),
        )
        .child(
            col()
                .key("biz-banner-info")
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            text(b.name)
                                .font(theme::SECTION_TITLE)
                                .color(t.text)
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            row()
                                .gap(4.0)
                                .center_y()
                                .child(icon(&STAR_ICON, 13.0).color(t.warning))
                                .child(text(rating).font(theme::CHIP_SUB).color(t.text_secondary)),
                        ),
                )
                .child(
                    text(caption)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                )
                .child(
                    text(address)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .wrap()
                        .max_lines(2)
                        .w_full(),
                ),
        )
}

fn catalog_section(s: &State, products: &[(usize, &Product)], t: &Tokens) -> El {
    let count = match products.len() {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };
    let header = row()
        .key("mcatalog-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(text("Tu catálogo").font(theme::SECTION_TITLE).color(t.text))
        .child(text(count).font(theme::CAPTION).color(t.text_secondary));

    let body = if products.is_empty() {
        col()
            .key("mcatalog-empty")
            .w_full()
            .py(20.0)
            .center()
            .gap(6.0)
            .child(
                text("Sin productos en el catálogo")
                    .font(theme::PANEL_TITLE)
                    .color(t.text),
            )
            .child(
                text("Los productos de este negocio aparecerán aquí.")
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .align(Align::Center),
            )
    } else {
        let mut list = row().key("mcatalog-grid").w_full().flex_wrap().gap(10.0);
        for (idx, product) in products {
            list = list.child(merchant_product_row(s, *idx, product, t));
        }
        list
    };

    col()
        .key("mcatalog")
        .w_full()
        .gap(10.0)
        .child(header)
        .child(body)
}

fn merchant_product_row(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    row()
        .key(format!("mprod-{idx}"))
        .w(300.0)
        .h(56.0)
        .px(10.0)
        .gap(10.0)
        .radius(12.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().key("thumb")
                .size(36.0, 36.0)
                .radius(8.0)
                .clip_rounded(8.0)
                .fill(t.control_strong)
                .child(image_el(photo, t.control_strong)),
        )
        .child(
            text(p.name)
                .font(theme::CARD_TITLE)
                .color(t.text)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(text(format_price(p.price)).font(theme::PRICE).color(t.text))
}

fn business_orders_section(orders: &[&PlacedOrder], business: &str, t: &Tokens) -> El {
    let count = match orders.len() {
        1 => "1 pedido".to_string(),
        n => format!("{n} pedidos"),
    };
    let header = row()
        .key("mbiz-orders-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text("Pedidos del negocio")
                .font(theme::SECTION_TITLE)
                .color(t.text),
        )
        .child(text(count).font(theme::CAPTION).color(t.text_secondary));

    let body = if orders.is_empty() {
        col()
            .key("mbiz-orders-empty")
            .w_full()
            .py(20.0)
            .center()
            .gap(6.0)
            .child(
                text("Sin pedidos aún")
                    .font(theme::PANEL_TITLE)
                    .color(t.text),
            )
            .child(
                text("Cuando un cliente pida de este negocio aparecerá aquí.")
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .align(Align::Center),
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
        .gap(10.0)
        .child(header)
        .child(body)
}

fn business_order_card(order: &PlacedOrder, business: &str, t: &Tokens) -> El {
    let items: Vec<(u32, &Product, i64)> = order
        .items
        .iter()
        .filter_map(|item| {
            catalog::PRODUCTS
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
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(order.number.clone())
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
                .child(confirmed_pill(t)),
        )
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
                    .truncate(),
                )
                .child(
                    text(format_price(subtotal))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        )
}

/// Courier admin home: express delivery KPIs, delivery list and courier group.
pub fn courier_admin_panel(s: &State, t: &Tokens) -> El {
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
        .gap(14.0)
        .child(kpi_row(
            "courier-kpis",
            [
                (
                    "courier-kpi-count",
                    deliveries.len().to_string(),
                    "Entregas express",
                ),
                ("courier-kpi-progress", in_progress.to_string(), "En curso"),
                ("courier-kpi-zone", zone.name.to_string(), "Zona actual"),
                ("courier-kpi-total", format_price(total), "Valor total"),
            ],
            t,
        ))
        .child(express_section(&deliveries, t))
        .child(couriers_group(t));

    panel_shell("panel-left", t).child(content)
}

fn express_section(deliveries: &[&PlacedOrder], t: &Tokens) -> El {
    let count = match deliveries.len() {
        1 => "1 entrega".to_string(),
        n => format!("{n} entregas"),
    };
    let header = row()
        .key("deliveries-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text("Entregas express")
                .font(theme::SECTION_TITLE)
                .color(t.text),
        )
        .child(text(count).font(theme::CAPTION).color(t.text_secondary));

    let body = if deliveries.is_empty() {
        col()
            .key("deliveries-empty")
            .w_full()
            .py(20.0)
            .center()
            .gap(6.0)
            .child(
                text("Sin entregas express todavía")
                    .font(theme::PANEL_TITLE)
                    .color(t.text)
                    .align(Align::Center),
            )
            .child(
                text("Cuando un cliente pida delivery express aparecerá aquí.")
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .max_w(360.0)
                    .wrap()
                    .align(Align::Center),
            )
    } else {
        let mut list = col().key("deliveries-list").w_full().gap(10.0);
        for order in deliveries {
            list = list.child(delivery_card(order, t));
        }
        list
    };

    col()
        .key("deliveries-section")
        .w_full()
        .gap(10.0)
        .child(header)
        .child(body)
}

fn delivery_card(order: &PlacedOrder, t: &Tokens) -> El {
    let address = if order.address.trim().is_empty() {
        "Sin dirección"
    } else {
        order.address.trim()
    };

    col()
        .key(format!("delivery-{}", order.number))
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(order.number.clone())
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
                .child(confirmed_pill(t)),
        )
        .child(
            text(address)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap()
                .max_lines(2)
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(order.payment.label())
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                )
                .child(
                    text(format_price(order.total))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        )
}

fn couriers_group(t: &Tokens) -> El {
    let header = row()
        .key("couriers-group-header")
        .w_full()
        .center_y()
        .child(
            text("Grupo de couriers")
                .font(theme::SECTION_TITLE)
                .color(t.text),
        );
    let card = col()
        .key("courier-group")
        .w_full()
        .px(16.0)
        .py(24.0)
        .center()
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(icon(&CUSTOMERS_ICON, 30.0).color(t.text_secondary))
        .child(
            text("Conecta tu grupo de couriers")
                .font(theme::PANEL_TITLE)
                .color(t.text)
                .align(Align::Center),
        )
        .child(
            text("Los couriers de tu zona aparecerán aquí con su estado en tiempo real.")
                .font(theme::BODY)
                .color(t.text_secondary)
                .max_w(380.0)
                .wrap()
                .align(Align::Center),
        );

    col()
        .key("couriers-group-section")
        .w_full()
        .gap(10.0)
        .child(header)
        .child(card)
}
