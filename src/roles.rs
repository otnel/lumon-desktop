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
    ACTIVITY_ICON, BANKNOTE_ICON, CHEVRON_RIGHT_ICON, CLOCK_ICON, CUSTOMERS_ICON, LOCATE_ICON,
    MAP_PIN_ICON, ORDERS_ICON, PRODUCTS_ICON, STAR_ICON, TAG_ICON, TRUCK_ICON,
};
use crate::location;
use crate::merchant::{self, MerchantProduct};
use crate::merchant_ui::{self, Metric, Tone};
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
fn negocio_shortcuts(s: &State, t: &Tokens) -> El {
    let shortcuts = [
        (1usize, "Pedidos", &ORDERS_ICON),
        (2, "Productos", &PRODUCTS_ICON),
        (3, "Promociones", &TAG_ICON),
        (5, "Horario", &CLOCK_ICON),
        (6, "Ubicaciones", &MAP_PIN_ICON),
        (7, "Equipo", &CUSTOMERS_ICON),
        (8, "Analíticas", &ACTIVITY_ICON),
    ];
    let mut deck = col().key("negocio-shortcuts").w_full().gap(10.0);
    for row_slice in [&shortcuts[..4], &shortcuts[4..]] {
        let mut row_el = row().w_full().gap(10.0);
        for (idx, label, glyph) in row_slice.iter().copied() {
            let active = s.selected == idx;
            row_el = row_el.child(interactive(
                row()
                    .key(format!("negocio-shortcut-{idx}"))
                    .role("button")
                    .label(label)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.accent)
                    .grow(1.0)
                    .min_w(0.0)
                    .h(58.0)
                    .padding(12.0)
                    .gap(9.0)
                    .radius(14.0)
                    .center_y()
                    .fill(if active { t.accent_soft } else { t.control })
                    .border(1.0, if active { t.accent } else { t.panel_border })
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .on_press(move |state: &mut State| state.selected = idx)
                    .child(icon(glyph, 17.0).color(if active {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }))
                    .child(
                        text(label)
                            .font(theme::CARD_TITLE)
                            .color(t.text)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            ));
        }
        deck = deck.child(row_el);
    }
    deck
}

/// Negocio -> Pedidos section.
fn cloud_order_stage(status: &str) -> u8 {
    match status {
        "PENDING" => 0,
        "ACCEPTED" | "PREPARING" => 1,
        "READY" | "OUT_FOR_DELIVERY" => 2,
        "COMPLETED" => 3,
        _ => 0,
    }
}

fn cloud_order_status_label(status: &str) -> &'static str {
    match status {
        "PENDING" => "Pendiente",
        "ACCEPTED" => "Aceptado",
        "PREPARING" => "Preparando",
        "READY" => "Listo",
        "OUT_FOR_DELIVERY" => "En camino",
        "COMPLETED" => "Entregado",
        "CANCELLED" => "Cancelado",
        "REJECTED" => "Rechazado",
        _ => "Pendiente",
    }
}

fn cloud_order_tone(status: &str) -> Tone {
    match status {
        "COMPLETED" => Tone::Success,
        "CANCELLED" | "REJECTED" => Tone::Danger,
        "PENDING" => Tone::Neutral,
        _ => Tone::Accent,
    }
}

fn order_tabs(filter: usize, counts: [usize; 5], t: &Tokens) -> El {
    let labels = ["Todos", "Nuevos", "Preparando", "Listos", "Entregados"];
    let mut tabs = row()
        .key("mbiz-order-tabs")
        .w_full()
        .flex_wrap()
        .gap(8.0);
    for (tab_idx, label) in labels.iter().enumerate() {
        let active = filter == tab_idx;
        tabs = tabs.child(interactive(
            row()
                .key(format!("mbiz-order-tab-{tab_idx}"))
                .role("tab")
                .label(*label)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(38.0)
                .px(14.0)
                .gap(7.0)
                .radius(14.0)
                .center_y()
                .fill(if active { t.accent_soft } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.merchant.order_filter = tab_idx)
                .child(
                    text(*label)
                        .font(theme::CHIP_TITLE)
                        .color(if active { t.accent_text } else { t.text }),
                )
                .child(
                    text(counts[tab_idx].to_string())
                        .font(theme::CHIP_SUB)
                        .color(if active { t.accent_text } else { t.text_secondary }),
                ),
        ));
    }
    tabs
}

fn cloud_orders_panel(s: &State, t: &Tokens) -> El {
    let filter = s.merchant.order_filter.min(4);
    let all = &s.cloud.merchant_orders;
    let idx = selected_business(s);
    let business = catalog::businesses().get(idx);
    let business_name = business.map(|b| b.name).unwrap_or("");
    let mut counts = [0usize; 5];
    counts[0] = all.len();
    for order in all {
        let stage = cloud_order_stage(&order.status) as usize + 1;
        if stage > 0 && stage < counts.len() {
            counts[stage] += 1;
        }
    }
    let filtered: Vec<&crate::cloud::CloudOrderData> = all
        .iter()
        .filter(|order| filter == 0 || cloud_order_stage(&order.status) as usize + 1 == filter)
        .collect();
    let mut content = merchant_ui::page_scroll("negocio-orders-scroll").child(
        merchant_ui::page_header(
            "negocio-orders-header",
            "PEDIDOS",
            "Pedidos",
            format!(
                "{business_name} · {} {}",
                all.len(),
                if all.len() == 1 { "pedido" } else { "pedidos" }
            ),
            None,
            t,
        ),
    );
    content = content.child(business_pills(s, t)).child(
        merchant_ui::surface("mbiz-order-tabs-card", t)
            .padding(12.0)
            .child(order_tabs(filter, counts, t)),
    );
    if filtered.is_empty() {
        content = content.child(merchant_ui::empty_state(
            "mbiz-orders-cloud-empty",
            &ORDERS_ICON,
            "Sin pedidos en esta etapa",
            "Los pedidos en línea de tu negocio aparecerán aquí.",
            None,
            t,
        ));
    } else {
        let mut list = col().key("mbiz-cloud-orders-list").w_full().gap(12.0);
        for order in filtered {
            list = list.child(cloud_order_card(order, t));
        }
        content = content.child(list);
    }
    panel_shell("panel-left", t).child(content)
}

fn cloud_order_card(order: &crate::cloud::CloudOrderData, t: &Tokens) -> El {
    let fulfilment = match order.fulfilment.as_str() {
        "DELIVERY" => "Delivery",
        "PICKUP" => "Recoger",
        _ => &order.fulfilment,
    };
    let payment = match order.payment.as_str() {
        "SINPE_MOVIL" => "SINPE Móvil",
        "CASH" => "Efectivo",
        "CARD" => "Tarjeta",
        _ => &order.payment,
    };
    let stage = cloud_order_stage(&order.status);
    let mut bar = row().w_full().gap(5.0);
    for step in 0..4u8 {
        bar = bar.child(
            el().grow(1.0)
                .min_w(0.0)
                .h(4.0)
                .radius(2.0)
                .fill(if step <= stage { t.accent } else { t.control_strong }),
        );
    }
    col()
        .key(format!("cloud-order-{}", order.reference))
        .w_full()
        .min_w(0.0)
        .padding(16.0)
        .gap(12.0)
        .radius(16.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(order.reference.clone())
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{fulfilment} · {payment} · {} art.",
                                order.item_count
                            ))
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate(),
                        ),
                )
                .child(merchant_ui::badge(
                    cloud_order_status_label(&order.status),
                    cloud_order_tone(&order.status),
                    t,
                )),
        )
        .child(
            text(order.headline.clone())
                .font(theme::BODY)
                .color(t.text)
                .wrap()
                .max_lines(2),
        )
        .child(bar)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text("Total del pedido")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(format_price(order.total))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        )
}

pub fn negocio_orders_panel(s: &State, t: &Tokens) -> El {
    if !s.cloud.merchant_orders.is_empty() {
        return cloud_orders_panel(s, t);
    }
    let idx = selected_business(s);
    let business = &catalog::businesses()[idx];
    let all_orders = business_orders(&s.orders, business.name);
    let filter = s.merchant.order_filter.min(4);
    let mut counts = [0usize; 5];
    counts[0] = all_orders.len();
    for order in &all_orders {
        let stage = merchant::order_stage(s, &order.number) as usize + 1;
        if stage > 0 && stage < counts.len() {
            counts[stage] += 1;
        }
    }
    let filtered: Vec<&PlacedOrder> = all_orders
        .iter()
        .copied()
        .filter(|order| filter == 0 || merchant::order_stage(s, &order.number) as usize + 1 == filter)
        .collect();
    let mut content = merchant_ui::page_scroll("negocio-orders-scroll").child(
        merchant_ui::page_header(
            "negocio-orders-header",
            "PEDIDOS",
            "Pedidos",
            format!(
                "{} · {} {}",
                business.name,
                all_orders.len(),
                if all_orders.len() == 1 { "pedido" } else { "pedidos" }
            ),
            None,
            t,
        ),
    );
    content = content
        .child(business_pills(s, t))
        .child(
            merchant_ui::surface("mbiz-order-tabs-card", t)
                .padding(12.0)
                .child(order_tabs(filter, counts, t)),
        );
    if filtered.is_empty() {
        content = content.child(merchant_ui::empty_state(
            "mbiz-orders-filtered-empty",
            &ORDERS_ICON,
            if all_orders.is_empty() {
                "Sin pedidos aún"
            } else {
                "Sin pedidos en esta etapa"
            },
            if all_orders.is_empty() {
                "Cuando un Cliente haga un pedido de este negocio aparecerá aquí."
            } else {
                "Prueba con otra etapa del pedido."
            },
            None,
            t,
        ));
    } else {
        let mut list = col().key("mbiz-orders").w_full().gap(12.0);
        for order in filtered {
            let stage = merchant::order_stage(s, &order.number);
            list = list.child(business_order_card(order, business.name, stage, t));
        }
        content = content.child(list);
    }
    panel_shell("panel-left", t).child(content)
}

fn compact_order_preview(
    key: String,
    number: String,
    status_label: &'static str,
    tone: Tone,
    meta: String,
    total: i64,
    stage: u8,
    t: &Tokens,
) -> El {
    let mut bar = row().w_full().gap(4.0);
    for step in 0..4u8 {
        bar = bar.child(
            el().grow(1.0)
                .min_w(0.0)
                .h(4.0)
                .radius(2.0)
                .fill(if step <= stage { t.accent } else { t.control_strong }),
        );
    }
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(number)
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(merchant_ui::badge(status_label, tone, t)),
        )
        .child(bar)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(meta)
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(text(format_price(total)).font(theme::PRICE).color(t.text)),
        )
}

fn preview_product_card(s: &State, idx: usize, product: &Product, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    row()
        .key(format!("negocio-preview-product-{idx}"))
        .w_full()
        .min_w(0.0)
        .h(72.0)
        .padding(8.0)
        .gap(10.0)
        .radius(12.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().size(48.0, 48.0)
                .radius(10.0)
                .clip_rounded(10.0)
                .fill(t.control_strong)
                .shrink()
                .child(image_el(photo, t.control_strong)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(product.name)
                        .font(theme::CHIP_TITLE)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(format_price(product.price))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        )
}

fn panel_catalog_preview(
    s: &State,
    business_idx: usize,
    products: &[(usize, &Product)],
    local_products: &[&MerchantProduct],
    t: &Tokens,
) -> El {
    let total = products.len() + local_products.len();
    let count = match total {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };
    let mut card = merchant_ui::surface("negocio-catalog-preview", t).child(
        merchant_ui::section_bar(
            "negocio-catalog-preview-header",
            "Tu catálogo",
            count,
            Some(merchant_ui::button(
                "negocio-catalog-preview-action",
                "Ver catálogo",
                Some(&CHEVRON_RIGHT_ICON),
                false,
                t,
                |state| state.selected = 2,
            )),
            t,
        ),
    );
    if total == 0 {
        card = card.child(merchant_ui::empty_state(
            "negocio-catalog-preview-empty",
            &PRODUCTS_ICON,
            "Sin productos todavía",
            "Agrega tu primer producto para empezar a vender.",
            Some(merchant_ui::button(
                "negocio-catalog-preview-add",
                "Nuevo producto",
                Some(&PRODUCTS_ICON),
                true,
                t,
                move |state| merchant::open_new(state, business_idx),
            )),
            t,
        ));
    } else {
        if !products.is_empty() {
            let mut grid = el()
                .key("negocio-catalog-preview-grid")
                .w_full()
                .auto_fit_columns(170.0)
                .gap(10.0);
            for (idx, product) in products.iter().take(4) {
                grid = grid.child(preview_product_card(s, *idx, product, t));
            }
            card = card.child(grid);
        }
        if !local_products.is_empty() {
            card = card.child(merchant_ui::info_note(
                format!(
                    "{} {} local{} editable{} en Productos.",
                    local_products.len(),
                    if local_products.len() == 1 { "producto" } else { "productos" },
                    if local_products.len() == 1 { "" } else { "s" },
                    if local_products.len() == 1 { "" } else { "s" },
                ),
                t,
            ));
        }
    }
    card
}

fn panel_orders_preview(s: &State, t: &Tokens) -> El {
    let idx = selected_business(s);
    let business = &catalog::businesses()[idx];
    let local_orders = business_orders(&s.orders, business.name);
    let cloud_orders = &s.cloud.merchant_orders;
    let total = if cloud_orders.is_empty() {
        local_orders.len()
    } else {
        cloud_orders.len()
    };
    let count = match total {
        1 => "1 pedido".to_string(),
        n => format!("{n} pedidos"),
    };
    let mut card = merchant_ui::surface("negocio-orders-preview", t).child(
        merchant_ui::section_bar(
            "negocio-orders-preview-header",
            "Pedidos recientes",
            count,
            Some(merchant_ui::button(
                "negocio-orders-preview-action",
                "Ver pedidos",
                Some(&CHEVRON_RIGHT_ICON),
                false,
                t,
                |state| state.selected = 1,
            )),
            t,
        ),
    );
    if total == 0 {
        card = card.child(merchant_ui::empty_state(
            "negocio-orders-preview-empty",
            &ORDERS_ICON,
            "Sin pedidos aún",
            "Los pedidos de tu negocio aparecerán aquí.",
            None,
            t,
        ));
    } else if !cloud_orders.is_empty() {
        let mut list = col().key("negocio-cloud-orders-preview").w_full().gap(10.0);
        for order in cloud_orders.iter().take(3) {
            list = list.child(compact_order_preview(
                format!("negocio-cloud-order-preview-{}", order.reference),
                order.reference.clone(),
                cloud_order_status_label(&order.status),
                cloud_order_tone(&order.status),
                format!("{} art. · {}", order.item_count, order.headline),
                order.total,
                cloud_order_stage(&order.status),
                t,
            ));
        }
        card = card.child(list);
    } else {
        let mut list = col().key("negocio-orders-preview-list").w_full().gap(10.0);
        for order in local_orders.iter().take(3) {
            let stage = merchant::order_stage(s, &order.number);
            let subtotal: i64 = order
                .items
                .iter()
                .filter(|item| {
                    catalog::products()
                        .get(item.product_idx)
                        .is_some_and(|p| p.business == business.name)
                })
                .map(|item| item.unit_price * item.qty as i64)
                .sum();
            list = list.child(compact_order_preview(
                format!("negocio-order-preview-{}", order.number),
                order.number.clone(),
                order_stage_label(order.fulfillment, stage),
                if stage >= 3 { Tone::Success } else { Tone::Accent },
                format!("{} · {}", order.fulfillment.label(), order.payment.label()),
                subtotal,
                stage,
                t,
            ));
        }
        card = card.child(list);
    }
    card
}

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

    let cloud_orders = s.cloud.merchant_orders.len();
    let displayed_orders = if cloud_orders > 0 {
        cloud_orders
    } else {
        orders.len()
    };
    let orders_delta = if cloud_orders > 0 {
        "En línea".to_string()
    } else {
        "En esta sesión".to_string()
    };
    let paused = merchant::business_paused(s);
    let subtitle = format!(
        "{} · {} min · {}",
        business.category, business.prep_minutes, business.address
    );
    let header = merchant_ui::page_header(
        "negocio-header",
        "PANEL",
        business.name,
        subtitle,
        Some(merchant_ui::badge(
            if paused { "Pedidos pausados" } else { "Abierto" },
            if paused { Tone::Warning } else { Tone::Success },
            t,
        )),
        t,
    );
    let workspace = row()
        .w_full()
        .flex_wrap()
        .items_start()
        .gap(14.0)
        .child(
            col()
                .grow(1.5)
                .min_w(360.0)
                .child(panel_catalog_preview(
                    s,
                    idx,
                    &products,
                    &local_products,
                    t,
                )),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(280.0)
                .child(panel_orders_preview(s, t)),
        );

    let mut content = merchant_ui::page_scroll("negocio-scroll")
        .child(header)
        .child(business_pills(s, t))
        .child(business_banner(s, idx, business, t))
        .child(merchant_ui::section_bar(
            "negocio-shortcuts-header",
            "Acciones rápidas",
            String::new(),
            None,
            t,
        ))
        .child(negocio_shortcuts(s, t))
        .child(merchant_ui::metric_grid(
            "biz-kpis",
            [
                Metric {
                    key: "biz-kpi-products",
                    eyebrow: "PRODUCTOS",
                    value: (products.len() + local_products.len()).to_string(),
                    detail: if local_products.is_empty() {
                        "En el catálogo".to_string()
                    } else {
                        format!("{} locales", local_products.len())
                    },
                    icon: &PRODUCTS_ICON,
                },
                Metric {
                    key: "biz-kpi-categories",
                    eyebrow: "CATEGORÍAS",
                    value: categories.len().to_string(),
                    detail: "En este negocio".to_string(),
                    icon: &TAG_ICON,
                },
                Metric {
                    key: "biz-kpi-orders",
                    eyebrow: "PEDIDOS",
                    value: displayed_orders.to_string(),
                    detail: orders_delta,
                    icon: &ORDERS_ICON,
                },
                Metric {
                    key: "biz-kpi-rating",
                    eyebrow: "CALIFICACIÓN",
                    value: rating_value,
                    detail: rating_count,
                    icon: &STAR_ICON,
                },
            ],
            t,
        ))
        .child(workspace);
    content = content.child(merchant_ui::info_note(
        "Panel en vivo: los datos de catálogo, pedidos y reseñas se cargan desde tu negocio cuando hay sesión en línea.",
        t,
    ));
    panel_shell("panel-left", t).child(content)
}

/// Business picker as horizontal pills, each with a tiny 26 px photo thumb.
fn business_pills(s: &State, t: &Tokens) -> El {
    let selected = selected_business(s);
    let indices: Vec<usize> = if s.account.is_some() {
        merchant::owned_business_index(s).into_iter().collect()
    } else {
        (0..catalog::businesses().len()).collect()
    };
    let mut pills = row().key("biz-pills").w_full().flex_wrap().gap(8.0);
    if indices.len() <= 1 {
        return pills;
    }
    for idx in indices {
        let business = &catalog::businesses()[idx];
        let active = selected == idx;
        let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
        let fallback = if active {
            t.control_strong
        } else {
            t.panel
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
                .h(40.0)
                .pl(6.0)
                .pr(12.0)
                .gap(8.0)
                .radius(20.0)
                .center_y()
                .fill(if active { t.accent_soft } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .hover_fill(if active { t.accent_soft } else { t.control_strong })
                .on_press(move |state: &mut State| state.negocio_business = idx)
                .child(
                    el().key("thumb")
                        .size(26.0, 26.0)
                        .radius(8.0)
                        .clip_rounded(8.0)
                        .fill(fallback)
                        .child(image_el(photo, fallback)),
                )
                .child(
                    text(business.name)
                        .font(theme::TAB_LABEL)
                        .color(if active { t.accent_text } else { t.text })
                        .truncate()
                        .help_when_truncated(business.name),
                ),
        ));
    }
    pills
}

/// Hero banner: 176 px business photo with a bottom-only scrim, identity and
/// real status/actions over the photo.
fn business_banner(s: &State, idx: usize, b: &Business, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let address = if b.address.trim().is_empty() {
        b.city
    } else {
        b.address
    };
    let meta = format!("{} · {} min · {}", b.city, b.prep_minutes, address);
    let paused = merchant::business_paused(s);
    let local = merchant::owned_business_index(s).is_some();

    let scrim = el()
        .key("biz-banner-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, rune::Color::TRANSPARENT),
                (0.42, rune::Color::BLACK.alpha(0.0)),
                (1.0, rune::Color::BLACK.alpha(0.88)),
            ],
        );

    let status = row()
        .h(26.0)
        .px(10.0)
        .radius(13.0)
        .center_y()
        .gap(6.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(if paused { t.warning } else { t.success }),
        )
        .child(
            text(if paused { "Pedidos pausados" } else { "Abierto" })
                .font(theme::CHIP_SUB)
                .color(t.text),
        );

    let mut actions = row().center_y().flex_wrap().gap(8.0).child(
        merchant_ui::button(
            "biz-banner-orders",
            "Ver pedidos",
            None,
            true,
            t,
            |state| state.selected = 1,
        ),
    );
    if local {
        actions = actions.child(merchant_ui::button(
            "biz-banner-edit",
            "Editar negocio",
            None,
            false,
            t,
            merchant::open_edit_business,
        ));
    }

    let overlay = col()
        .key("biz-banner-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(10.0)
        .justify_between()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(status),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .items_end()
                .justify_between()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(200.0)
                        .gap(2.0)
                        .child(
                            text(b.category)
                                .font(theme::EYEBROW)
                                .color(rune::Color::WHITE.alpha(0.86)),
                        )
                        .child(
                            text(b.name)
                                .font(theme::PRODUCT_TITLE)
                                .color(rune::Color::WHITE)
                                .truncate(),
                        )
                        .child(
                            text(meta.clone())
                                .font(theme::CAPTION)
                                .color(rune::Color::WHITE.alpha(0.86))
                                .truncate()
                                .help_when_truncated(meta),
                        ),
                )
                .child(actions),
        );

    col()
        .key("biz-banner")
        .w_full()
        .h(176.0)
        .radius(18.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(18.0)
        .child(
            el().key("biz-banner-photo")
                .w_full()
                .h_full()
                .child(image_el(photo, t.control_strong)),
        )
        .child(scrim)
        .child(overlay)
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

    let mut body = col().w_full().gap(12.0);
    if products.is_empty() && local.is_empty() {
        body = body.child(merchant_ui::empty_state(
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
                .auto_fit_columns(220.0)
                .gap(12.0);
            for (idx, product) in products {
                list = list.child(merchant_product_card(s, *idx, product, t));
            }
            body = body.child(list);
        }
        if !local.is_empty() {
            let mut local_list = col().key("mcatalog-local").w_full().gap(12.0);
            for product in local {
                local_list = local_list.child(merchant::local_product_row(product, t));
            }
            body = body.child(local_list);
        }
    }

    col()
        .key("mcatalog")
        .w_full()
        .gap(12.0)
        .child(merchant_ui::section_bar(
            "mcatalog-header",
            "Catálogo publicado",
            count,
            None,
            t,
        ))
        .child(body)
}

/// Negocio -> Productos section.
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

    let mut content = merchant_ui::page_scroll("merchant-catalog-scroll")
        .child(merchant_ui::page_header(
            "merchant-catalog-header",
            "CATÁLOGO",
            "Productos",
            format!(
                "{} · {} productos · {} categorías",
                business.name,
                products.len() + local.len(),
                categories.len()
            ),
            Some(merchant::add_button("merchant-add-product-page", t, idx)),
            t,
        ))
        .child(business_pills(s, t));

    if !categories.is_empty() {
        let mut category_chips = row()
            .key("merchant-categories")
            .w_full()
            .flex_wrap()
            .gap(8.0);
        for category in &categories {
            category_chips = category_chips.child(
                row()
                    .h(28.0)
                    .px(10.0)
                    .radius(14.0)
                    .center_y()
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text(category.clone())
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            );
        }
        content = content.child(
            merchant_ui::surface("merchant-categories-card", t)
                .padding(14.0)
                .gap(10.0)
                .child(merchant_ui::section_bar(
                    "merchant-categories-header",
                    "Categorías del catálogo",
                    format!("{}", categories.len()),
                    None,
                    t,
                ))
                .child(category_chips),
        );
    }
    content = content
        .child(merchant::category_manager(s, idx, t))
        .child(merchant_ui::info_note(
            "Los productos locales se guardan en este dispositivo y se muestran en tu catálogo de Negocio. La publicación en el catálogo público del Cliente llegará con el backend.",
            t,
        ))
        .child(catalog_section(s, idx, &products, t));
    panel_shell("panel-left", t).child(content)
}

fn reviews_card(s: &State, business: &Business, t: &Tokens) -> El {
    let rating_label = if business.rating_count == 0 {
        "Sin reseñas todavía".to_string()
    } else {
        format!(
            "{} · {} {}",
            format_rating(business.rating),
            business.rating_count,
            if business.rating_count == 1 {
                "reseña"
            } else {
                "reseñas"
            }
        )
    };
    let mut card = merchant_ui::surface("mbiz-reviews-card", t)
        .padding(18.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(merchant_ui::icon_tile(&STAR_ICON, 38.0, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text("Reseñas de clientes").font(theme::PANEL_TITLE).color(t.text))
                        .child(
                            text(rating_label.clone())
                                .font(theme::CAPTION)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(
                            text(if business.rating_count == 0 {
                                "—".to_string()
                            } else {
                                format_rating(business.rating)
                            })
                            .font(theme::STAT)
                            .color(t.text),
                        )
                        .child(icon(&STAR_ICON, 16.0).color(t.warning)),
                ),
        );
    if s.cloud.merchant_reviews.is_empty() {
        card = card.child(merchant_ui::info_note(
            "Las reseñas en línea de tu negocio aparecerán aquí cuando la API las devuelva.",
            t,
        ));
    } else {
        for (idx, review) in s.cloud.merchant_reviews.iter().take(3).enumerate() {
            if idx > 0 {
                card = card.child(merchant_ui::divider(t));
            }
            let comment = if review.comment.trim().is_empty() {
                "Sin comentario".to_string()
            } else {
                review.comment.clone()
            };
            card = card.child(
                col()
                    .key(format!("mbiz-review-{idx}"))
                    .w_full()
                    .gap(4.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .gap(8.0)
                            .child(
                                text(review.author.clone())
                                    .font(theme::CARD_TITLE)
                                    .color(t.text)
                                    .truncate()
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(merchant_ui::meta_chip(
                                &STAR_ICON,
                                format!("{}", review.rating),
                                t,
                            )),
                    )
                    .child(
                        text(comment)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .wrap()
                            .max_lines(2),
                    ),
            );
        }
    }
    card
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
        merchant_ui::empty_state(
            "mbiz-customers-empty",
            &CUSTOMERS_ICON,
            "Sin clientes aún",
            "Los pedidos de esta sesión alimentan este resumen. Los perfiles e historial de clientes llegarán cuando se conecte el backend.",
            Some(switch_to_cliente_action("mbiz-customers-empty-action", t)),
            t,
        )
    } else {
        let mut list = col().key("mbiz-customers-orders").w_full().gap(12.0);
        for order in &orders {
            let stage = merchant::order_stage(s, &order.number);
            list = list.child(business_order_card(order, business.name, stage, t));
        }
        list
    };

    let content = merchant_ui::page_scroll("negocio-customers-scroll")
        .child(merchant_ui::page_header(
            "mbiz-customers-header",
            "CLIENTES",
            "Clientes",
            format!(
                "{} · {} {}",
                business.name,
                orders.len(),
                if orders.len() == 1 { "pedido" } else { "pedidos" }
            ),
            None,
            t,
        ))
        .child(business_pills(s, t))
        .child(merchant_ui::metric_grid(
            "mbiz-customers-kpis",
            [
                Metric {
                    key: "mbiz-kpi-orders",
                    eyebrow: "PEDIDOS",
                    value: orders.len().to_string(),
                    detail: "En esta sesión".to_string(),
                    icon: &ORDERS_ICON,
                },
                Metric {
                    key: "mbiz-kpi-units",
                    eyebrow: "UNIDADES VENDIDAS",
                    value: units.to_string(),
                    detail: "Productos de este negocio".to_string(),
                    icon: &TAG_ICON,
                },
                Metric {
                    key: "mbiz-kpi-revenue",
                    eyebrow: "INGRESOS",
                    value: format_price(revenue),
                    detail: "Pedidos del negocio".to_string(),
                    icon: &BANKNOTE_ICON,
                },
                Metric {
                    key: "mbiz-kpi-avg",
                    eyebrow: "TICKET PROMEDIO",
                    value: format_price(avg),
                    detail: "Por pedido".to_string(),
                    icon: &STAR_ICON,
                },
            ],
            t,
        ))
        .child(reviews_card(s, business, t))
        .child(merchant_ui::section_bar(
            "mbiz-customers-orders-header",
            "Compras de clientes",
            match orders.len() {
                1 => "1 pedido".to_string(),
                n => format!("{n} pedidos"),
            },
            None,
            t,
        ))
        .child(merchant_ui::info_note(
            "Los perfiles de clientes, direcciones e historial llegarán con el backend. Este resumen solo usa pedidos reales de la sesión.",
            t,
        ))
        .child(body);
    panel_shell("panel-left", t).child(content)
}

/// Catalog card: photo-first, category, name and price.
fn merchant_product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    col()
        .key(format!("mprod-{idx}"))
        .w_full()
        .min_w(0.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(14.0)
        .child(
            el()
                .w_full()
                .h(116.0)
                .fill(t.control_strong)
                .clip_rounded(14.0)
                .child(image_el(photo, t.control_strong)),
        )
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .child(
                    text(p.category)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                )
                .child(
                    text(p.name)
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .wrap()
                        .max_lines(2)
                        .help_when_truncated(p.name),
                )
                .child(
                    text(format_price(p.price))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        )
}

/// Dots-and-segments progress timeline; stage 0 (Confirmado) is active for
/// every session order. Pickup orders use pickup-specific labels for the last
/// two stages, matching the tracking dialog.
fn order_stage_label(fulfillment: Fulfillment, stage: u8) -> &'static str {
    match (stage, fulfillment) {
        (2, Fulfillment::Pickup) => "Listo para retirar",
        (3, Fulfillment::Pickup) => "Retirado",
        _ => ORDER_STAGES.get(stage as usize).copied().unwrap_or("Confirmado"),
    }
}

fn order_timeline(number: &str, fulfillment: Fulfillment, stage: u8, t: &Tokens) -> El {
    let mut steps = row()
        .key(format!("mbiz-order-timeline-{number}"))
        .w_full()
        .gap(8.0);
    for (idx, label) in ORDER_STAGES.iter().enumerate() {
        let step_label = if idx == 2 && fulfillment == Fulfillment::Pickup {
            "Listo para retirar"
        } else if idx == 3 && fulfillment == Fulfillment::Pickup {
            "Retirado"
        } else {
            *label
        };
        let position = idx as u8;
        let current = position == stage;
        let done = position <= stage;
        let mut rail = row().w_full().center_y().gap(5.0).child(
            el().key(format!("mbiz-order-dot-{number}-{idx}"))
                .size(9.0, 9.0)
                .radius(4.5)
                .fill(if done { t.accent } else { t.control_strong })
                .border(1.0, if done { t.accent } else { t.panel_border }),
        );
        if idx + 1 < ORDER_STAGES.len() {
            rail = rail.child(
                el().key(format!("mbiz-order-seg-{number}-{idx}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(2.0)
                    .radius(1.0)
                    .fill(if done { t.accent } else { t.control_strong }),
            );
        }
        steps = steps.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(5.0)
                .child(rail)
                .child(
                    text(step_label)
                        .font(theme::CHIP_SUB)
                        .color(if current { t.text } else { t.text_secondary })
                        .truncate(),
                ),
        );
    }
    steps
}

fn business_order_card(order: &PlacedOrder, business: &str, stage: u8, t: &Tokens) -> El {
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

    let mut names = col().key("mbiz-order-names").w_full().gap(5.0);
    for (qty, product, line) in items.iter().take(3) {
        names = names.child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    text(format!("{qty} × {}", product.name))
                        .font(theme::TAB_LABEL)
                        .color(t.text)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(format_price(*line))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    }
    if items.len() > 3 {
        names = names.child(
            text(format!("+{} más", items.len() - 3))
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );
    }

    let footer_right = if stage < 3 {
        let number = order.number.clone();
        merchant_ui::button(
            format!("mbiz-order-advance-{}", order.number),
            format!("Avanzar a {}", order_stage_label(order.fulfillment, stage + 1)),
            None,
            true,
            t,
            move |state: &mut State| merchant::advance_order_stage(state, &number),
        )
    } else {
        merchant_ui::badge("Completado", Tone::Success, t)
    };

    col()
        .key(format!("mbiz-order-{}", order.number))
        .w_full()
        .min_w(0.0)
        .padding(16.0)
        .gap(12.0)
        .radius(16.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(order.number.clone())
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{} · {}",
                                order.fulfillment.label(),
                                order.payment.label()
                            ))
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate(),
                        ),
                )
                .child(merchant_ui::badge(
                    order_stage_label(order.fulfillment, stage),
                    if stage >= 3 { Tone::Success } else { Tone::Accent },
                    t,
                )),
        )
        .child(order_timeline(&order.number, order.fulfillment, stage, t))
        .child(names)
        .child(merchant_ui::divider(t))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            text("Total")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        )
                        .child(
                            text(format_price(subtotal))
                                .font(theme::PRICE)
                                .color(t.text),
                        ),
                )
                .child(footer_right),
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
