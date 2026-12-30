//! Role-specific home panels — Negocio (merchant) and Courier admin.
//!
//! Merchant views combine the account-owned local catalog with API orders and
//! session orders. Courier admin views use Fleet Node data when connected.
//! Empty and unavailable states stay explicit.

use rune::{Align, El, Icon, ScrollSpec, SurfaceFit, col, el, icon, row, text};

use crate::State;
use crate::catalog::{self, Business, Product};
use crate::home::format_price;
use crate::icons::{
    BANKNOTE_ICON, CHEVRON_RIGHT_ICON, CLOCK_ICON, CUSTOMERS_ICON, LOCATE_ICON,
    MAP_PIN_ICON, ORDERS_ICON, PRODUCTS_ICON, STAR_ICON, TAG_ICON, TRUCK_ICON,
};
use crate::location;
use crate::merchant::{self, MerchantProduct, ProductFilter};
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
            .fill(fallback),
    }
}

/// Rating label with the Costa Rican decimal comma: `5,0`.
fn format_rating(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

fn business_orders(s: &State) -> Vec<&PlacedOrder> {
    s.orders.iter()
        .filter(|order| order.items.iter().any(|item| item.resolved_index().is_some_and(|idx| merchant::owns_product(s, idx))))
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
                    text(merchant_ui::sentence_case(kpi.eyebrow))
                        .font(theme::CAPTION)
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
    let _ = eyebrow;
    row()
        .key(key)
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            text(title)
                .font(theme::SECTION_TITLE)
                .color(t.text)
                .truncate(),
        )
        .child(
            row()
                .key(format!("{key}-count"))
                .center_y()
                .child(text(count).font(theme::CAPTION).color(t.text_secondary)),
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
            .focus_ring(2.0, 2.0, t.focus)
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

/// Negocio -> Pedidos section.
fn cloud_order_stage(status: &str) -> Option<u8> {
    match status {
        "PENDING" => Some(0),
        "ACCEPTED" | "PREPARING" => Some(1),
        "READY" | "OUT_FOR_DELIVERY" => Some(2),
        "COMPLETED" => Some(3),
        _ => None,
    }
}

fn cloud_order_status_label(order: &crate::cloud::CloudOrderData) -> &'static str {
    let pickup = order.fulfilment == "PICKUP";
    match order.status.as_str() {
        "PENDING" => "Nuevo",
        "ACCEPTED" => "Aceptado",
        "PREPARING" => "En preparación",
        "READY" if pickup => "Listo para retirar",
        "READY" => "Listo para enviar",
        "OUT_FOR_DELIVERY" => "En camino",
        "COMPLETED" if pickup => "Retirado",
        "COMPLETED" => "Entregado",
        "CANCELLED" => "Cancelado",
        "REJECTED" => "Rechazado",
        _ => "Sin confirmar",
    }
}

fn cloud_order_tone(status: &str) -> Tone {
    match status {
        "COMPLETED" => Tone::Success,
        "CANCELLED" | "REJECTED" => Tone::Danger,
        "PENDING" => Tone::Warning,
        "ACCEPTED" | "PREPARING" | "READY" | "OUT_FOR_DELIVERY" => Tone::Accent,
        _ => Tone::Neutral,
    }
}

fn select_orders(s: &mut State, filter: usize) {
    s.merchant.order_filter = filter;
    s.go_to(1);
    if s.cloud.uses_cloud_orders() && !s.cloud.order_queues[filter].loaded {
        crate::cloud::request_orders(s, filter, false);
    }
}

fn order_tabs(filter: usize, labels: &[&str], counts: Option<&[usize]>, t: &Tokens) -> El {
    let choices = labels.iter().enumerate().map(|(i, label)| {
        let label = counts.map_or_else(|| label.to_string(), |counts| format!("{label}  {}", counts[i]));
        crate::ui::choice_pill(
            format!("mbiz-order-tab-{i}"), label.clone(), label, filter == i, t,
            move |s| select_orders(s, i),
        )
    }).collect();
    crate::ui::choice_group("mbiz-order-tabs", "Filtrar pedidos por estado", true, choices)
        .w_full().flex_wrap()
}

fn cloud_order_counts(s: &State) -> Option<[usize; crate::cloud::ORDER_FILTERS.len()]> {
    if let Some(summary) = &s.cloud.order_counts {
        return Some(summary.by_filter());
    }
    let all = &s.cloud.order_queues[0];
    if all.cursor.is_some() || (!all.loaded && all.items.is_empty()) {
        return None;
    }
    Some(crate::cloud::ORDER_FILTERS.map(|statuses| {
        all.items.iter().filter(|o| statuses.is_empty() || statuses.contains(&o.status.as_str())).count()
    }))
}

fn cloud_orders_panel(s: &State, t: &Tokens) -> El {
    let filter = s.merchant.order_filter.min(crate::cloud::ORDER_FILTERS.len() - 1);
    let online = s.cloud.enabled && s.cloud.token.is_some() && crate::cloud::owner_cloud_id(s).is_some();
    let queue = &s.cloud.order_queues[if online { filter } else { 0 }];
    let labels = ["Todos", "Nuevos", "En preparación", "Listos", "En camino", "Completados", "Cancelados o rechazados"];
    let counts = cloud_order_counts(s);
    let action = (online && !queue.loading).then(|| merchant_ui::button(
        "mbiz-orders-refresh", "Actualizar", None, false, t,
        move |s| { crate::cloud::request_orders(s, filter, false); },
    ));
    let mut content = merchant_ui::page_scroll("negocio-orders-scroll")
        .on_scroll_tail_gap_if(260.0, move |state: &mut State, far| {
            !far && state.merchant.order_filter == filter && !state.cloud.order_queues[filter].failed
                && crate::cloud::request_orders(state, filter, true)
        })
        .child(merchant_ui::page_header(
            "negocio-orders-header", "PEDIDOS", "Pedidos",
            "Pedidos en línea · Solo consulta", action, t,
        ))
        .child(order_tabs(filter, &labels, counts.as_ref().map(|values| values.as_slice()), t));
    let statuses = crate::cloud::ORDER_FILTERS[filter];
    let mut list = col().key("mbiz-cloud-orders-list").w_full().gap(10.0);
    let mut visible = 0;
    for order in &queue.items {
        if statuses.is_empty() || statuses.contains(&order.status.as_str()) {
            list = list.child(cloud_order_card(order, t));
            visible += 1;
        }
    }
    if visible > 0 {
        content = content.child(list);
    }
    if queue.failed {
        let more = queue.more;
        content = content.child(merchant_ui::shortcut(
            "mbiz-orders-retry", &crate::icons::ALERT_ICON,
            if more { "No se pudieron cargar más pedidos" } else { "No se pudieron actualizar los pedidos" },
            if visible > 0 { "Conservamos la lista anterior. Volver a intentar" } else { "Volver a intentar" },
            Tone::Warning,
            Some(|state| {
                let filter = state.merchant.order_filter;
                let more = state.cloud.order_queues[filter].more;
                crate::cloud::request_orders(state, filter, more);
            }),
            t,
        ));
    } else if queue.loading {
        content = content.child(merchant_ui::info_note(
            if queue.more { "Cargando más pedidos…" } else { "Actualizando pedidos…" }, t
        ).key("mbiz-orders-loading"));
    } else if queue.cursor.is_some() && online {
        // A short page can leave the tail inside the threshold. Re-arm on the
        // next page even if the viewport has not moved since the last fetch.
        content = content.child(merchant_ui::button(
            "mbiz-orders-more", "Ver más pedidos", None, false, t,
            move |s| { crate::cloud::request_orders(s, filter, true); },
        ).on_visible(move |state: &mut State, visible, _| {
            if visible && state.merchant.order_filter == filter && !state.cloud.order_queues[filter].failed {
                crate::cloud::request_orders(state, filter, true);
            }
        }));
    } else if visible == 0 {
        let reset = (filter != 0).then(|| merchant_ui::button(
            "mbiz-orders-show-all", "Ver todos", None, false, t, |state| select_orders(state, 0),
        ));
        content = content.child(merchant_ui::empty_state(
            "mbiz-orders-cloud-empty", &ORDERS_ICON,
            if filter == 0 { "Aún no hay pedidos" } else { "Sin pedidos en esta etapa" },
            if filter == 0 { "Aquí verás los pedidos que reciba tu negocio." } else { "Elige otra etapa para ver los demás pedidos." },
            reset, t,
        ));
    }
    panel_shell("panel-left", t).child(content)
}

fn order_progress(stage: u8, t: &Tokens) -> El {
    let mut bar = row().w_full().gap(5.0);
    for step in 0..4u8 {
        bar = bar.child(
            el().grow(1.0).min_w(0.0).h(4.0).radius(2.0)
                .fill(if step <= stage { t.accent } else { t.control_strong }),
        );
    }
    bar
}

fn cloud_order_card(order: &crate::cloud::CloudOrderData, t: &Tokens) -> El {
    let fulfilment = match order.fulfilment.as_str() {
        "DELIVERY" => "Entrega a domicilio",
        "PICKUP" => "Retiro en el negocio",
        _ => "Entrega sin confirmar",
    };
    let payment = match order.payment.as_str() {
        "SINPE_MOVIL" => "SINPE Móvil",
        "CASH" => "Efectivo",
        "CARD" => "Tarjeta",
        _ => "Pago sin confirmar",
    };
    let stage = cloud_order_stage(&order.status);
    let mut card = col()
        .key(format!("cloud-order-{}", order.reference))
        .w_full()
        .min_w(0.0)
        .padding(16.0)
        .gap(12.0)
        .radius(crate::ui::CARD_RADIUS)
        .fill(t.panel)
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
                    cloud_order_status_label(order),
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
        ;
    if let Some(stage) = stage {
        card = card.child(order_progress(stage, t));
    }
    card.child(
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
    if s.cloud.uses_cloud_orders() {
        return cloud_orders_panel(s, t);
    }
    let Some(idx) = merchant::owned_business_index(s) else { return merchant::business_setup_panel(s, t); };
    let business = &catalog::businesses()[idx];
    let all_orders = business_orders(s);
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
                "{} · {} {} de esta sesión",
                business.name,
                all_orders.len(),
                if all_orders.len() == 1 { "pedido" } else { "pedidos" }
            ),
            None,
            t,
        ),
    );
    content = content.child(order_tabs(
        filter, &["Todos", "Nuevos", "En preparación", "Listos o en camino", "Completados"], Some(&counts), t,
    ));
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
                "Aquí verás los pedidos de este negocio durante esta sesión."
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
            list = list.child(business_order_card(s, order, stage, t));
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
    stage: Option<u8>,
    t: &Tokens,
) -> El {
    let mut preview = col()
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
        ;
    if let Some(step) = stage {
        preview = preview.child(order_progress(step, t));
    }
    preview.child(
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

fn preview_product_card(s: &State, product: &MerchantProduct, online: bool, t: &Tokens) -> El {
    let id = product.id;
    let (label, tone) = match product.visibility() {
        ProductFilter::Hidden => ("Oculto", Tone::Neutral),
        ProductFilter::SoldOut => ("Agotado", Tone::Warning),
        _ => ("Disponible", Tone::Success),
    };
    interactive(row()
        .key(format!("negocio-preview-product-{id}"))
        .role("button").label(format!("Editar {}. {label}", product.name))
        .focusable(true).press_on_return().focus_ring(2.0, 2.0, t.focus)
        .w_full().min_w(0.0).h(66.0).px(6.0).gap(10.0).center_y()
        .radius(crate::ui::CONTROL_RADIUS)
        .hover_fill(t.control).press_fill(t.press)
        .on_press(move |s: &mut State| merchant::edit_product(s, id, online))
        .child(merchant::product_thumbnail(s, product, t))
        .child(col().grow(1.0).min_w(0.0).gap(3.0)
            .child(text(product.name.clone()).font(theme::CARD_TITLE).color(t.text)
                .truncate().help_when_truncated(product.name.clone()))
            .child(text(format_price(product.price)).font(theme::CAPTION).color(t.text_secondary)))
        .child(merchant_ui::badge(label, tone, t))
        .child(icon(&CHEVRON_RIGHT_ICON, 14.0).color(t.text_secondary)))
}

fn panel_catalog_preview(s: &State, products: &[&MerchantProduct], online: bool, t: &Tokens) -> El {
    let mut card = merchant_ui::surface("negocio-catalog-preview", t).child(
        merchant_ui::section_bar(
            "negocio-catalog-preview-header", "Productos",
            String::new(),
            Some(merchant_ui::button(
                "negocio-catalog-preview-action", "Ver catálogo", Some(&CHEVRON_RIGHT_ICON), false, t,
                |state| open_catalog(state, ProductFilter::All),
            )), t,
        ),
    );
    if online && s.cloud.store.failed {
        card = card.child(merchant_ui::info_note("No se pudo actualizar el catálogo.", t));
    } else if online && s.cloud.store.loading && products.is_empty() {
        card = card.child(merchant_ui::info_note("Cargando productos…", t));
    } else if products.is_empty() {
        card = card.child(merchant_ui::empty_state(
            "negocio-catalog-preview-empty", &PRODUCTS_ICON,
            "Sin productos todavía", "Aquí podrás revisar precios y existencias.", None, t,
        ));
    }
    if !products.is_empty() {
        let mut list = col().key("negocio-catalog-preview-grid").w_full().gap(4.0);
        for product in products.iter().take(4) {
            list = list.child(preview_product_card(s, product, online, t));
        }
        card = card.child(list);
    }
    card
}

fn panel_orders_preview(s: &State, local_orders: &[&PlacedOrder], t: &Tokens) -> El {
    let cloud_orders = &s.cloud.order_queues[0].items;
    let total = if !s.cloud.uses_cloud_orders() {
        local_orders.len()
    } else {
        cloud_orders.len()
    };
    let mut card = merchant_ui::surface("negocio-orders-preview", t).child(
        merchant_ui::section_bar(
            "negocio-orders-preview-header",
            "Pedidos recientes",
            String::new(),
            Some(merchant_ui::button(
                "negocio-orders-preview-action",
                "Ver pedidos",
                Some(&CHEVRON_RIGHT_ICON),
                false,
                t,
                |state| select_orders(state, 0),
            )),
            t,
        ),
    );
    if s.cloud.order_queues[0].failed {
        card = card.child(merchant_ui::info_note("No se pudieron actualizar los pedidos.", t));
    } else if s.cloud.order_queues[0].loading && total == 0 {
        return card.child(merchant_ui::info_note("Buscando pedidos…", t));
    }
    if total == 0 && !s.cloud.order_queues[0].failed {
        card = card.child(merchant_ui::empty_state(
            "negocio-orders-preview-empty",
            &ORDERS_ICON,
            "Sin pedidos aún",
            "Los pedidos de tu negocio aparecerán aquí.",
            None,
            t,
        ));
    } else if s.cloud.uses_cloud_orders() {
        let mut list = col().key("negocio-cloud-orders-preview").w_full().gap(10.0);
        for order in cloud_orders.iter().take(3) {
            list = list.child(compact_order_preview(
                format!("negocio-cloud-order-preview-{}", order.reference),
                order.reference.clone(),
                cloud_order_status_label(order),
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
                    item.resolved_index().is_some_and(|idx| merchant::owns_product(s, idx))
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
                Some(stage),
                t,
            ));
        }
        card = card.child(list);
    }
    card
}

fn negocio_priority_panel(
    s: &State, products: &[&MerchantProduct], pending: usize, online: bool, t: &Tokens,
) -> Option<El> {
    let mut tasks = Vec::new();
    if pending > 0 {
        tasks.push(merchant_ui::shortcut(
            "negocio-priority-orders", &ORDERS_ICON,
            if pending == 1 { "1 pedido nuevo".into() } else { format!("{pending} pedidos nuevos") },
            "Revisar pedidos", Tone::Warning, Some(|state| select_orders(state, 1)), t,
        ));
    }
    if merchant::business_paused(s) {
        tasks.push(merchant_ui::shortcut(
            "negocio-priority-paused", &CLOCK_ICON, "Pedidos pausados", "Revisar disponibilidad",
            Tone::Warning, Some(|s| s.go_to(6)), t,
        ));
    }
    let sold_out = products.iter().filter(|p| p.visibility() == ProductFilter::SoldOut).count();
    if online && s.cloud.store.failed {
        tasks.push(merchant_ui::shortcut(
            "negocio-priority-catalog", &PRODUCTS_ICON, "Catálogo sin actualizar", "Volver a cargar",
            Tone::Warning, Some(|s| { crate::cloud::store::request_page(s, s.cloud.store.more); }), t,
        ));
    } else if products.is_empty() && !(online && s.cloud.store.loading) {
        tasks.push(merchant_ui::shortcut(
            "negocio-priority-catalog", &PRODUCTS_ICON, "Agrega tu primer producto",
            if online { "Puedes guardarlo oculto hasta que quieras publicarlo." }
                else { "Solo aparecerá en el catálogo de este equipo." }, Tone::Accent, Some(|s| {
                if let Some(idx) = merchant::owned_business_index(s) {
                    s.disclosure.local_catalog = false;
                    merchant::open_new(s, idx);
                }
            }), t,
        ));
    } else if sold_out > 0 {
        tasks.push(merchant_ui::shortcut(
            "negocio-priority-stock", &PRODUCTS_ICON,
            if sold_out == 1 { "1 producto agotado".into() } else { format!("{sold_out} productos agotados") },
            "Reponer existencias", Tone::Warning, Some(|s| open_catalog(s, ProductFilter::SoldOut)), t,
        ));
    } else if !products.is_empty() && products.iter().all(|p| p.visibility() == ProductFilter::Hidden)
        && !(online && s.cloud.store.cursor.is_some()) {
        tasks.push(merchant_ui::shortcut(
            "negocio-priority-hidden", &PRODUCTS_ICON, "Todos tus productos están ocultos",
            "Revisar visibilidad", Tone::Warning, Some(|s| open_catalog(s, ProductFilter::Hidden)), t,
        ));
    }
    if tasks.is_empty() { return None; }
    let mut line = row().key("negocio-priorities").w_full().flex_wrap().gap(10.0);
    for task in tasks { line = line.child(task); }
    Some(line)
}

pub fn negocio_panel(s: &State, t: &Tokens) -> El {
    let Some(idx) = merchant::owned_business_index(s) else { return merchant::business_setup_panel(s, t); };
    let business = &catalog::businesses()[idx];
    let online = crate::cloud::owner_cloud_id(s).is_some();
    let products = merchant::products_for(s, idx, online);
    let available = products.iter().filter(|p| p.visibility() == ProductFilter::Available).count();
    let orders = if s.cloud.uses_cloud_orders() { Vec::new() } else { business_orders(s) };
    let queue = &s.cloud.order_queues[0];
    let (total, pending, order_note) = if !s.cloud.uses_cloud_orders() {
        (orders.len().to_string(), orders.iter().filter(|order| merchant::order_stage(s, &order.number) == 0).count(), "En esta sesión")
    } else if queue.failed {
        ("—".into(), 0, "Sin actualizar")
    } else if let Some(counts) = cloud_order_counts(s) {
        (counts[0].to_string(), counts[1], "En línea")
    } else if queue.loading && !queue.loaded {
        ("—".into(), 0, "Cargando…")
    } else {
        (queue.items.len().to_string(), queue.items.iter().filter(|o| o.status == "PENDING").count(), "Cargados")
    };
    let ratings = match business.rating_count {
        0 => "Sin reseñas".to_string(),
        1 => "1 reseña".to_string(),
        n => format!("{n} reseñas"),
    };
    let rating = if business.rating_count == 0 { "Nuevo".into() } else { format_rating(business.rating) };
    let catalog_unavailable = online && products.is_empty() && (s.cloud.store.loading || s.cloud.store.failed);
    let loaded = online && s.cloud.store.cursor.is_some();
    let catalog_note = if online && s.cloud.store.failed { "Sin actualizar" }
        else if catalog_unavailable { "Cargando…" }
        else if loaded { "Cargados" }
        else if online { "En línea" } else { "En este equipo" };
    let mut content = merchant_ui::page_scroll("negocio-scroll")
        .child(business_banner(s, idx, business, !products.is_empty(), t));
    if let Some(actions) = negocio_priority_panel(s, &products, pending, online, t) {
        content = content.child(actions);
    }
    if !online && products.is_empty() && orders.is_empty() && !s.cloud.uses_cloud_orders() {
        let start = merchant_ui::surface("negocio-start", t)
            .child(merchant_ui::section_bar("negocio-start-header", "Prepara tu negocio", String::new(), None, t))
            .child(merchant_ui::shortcut("negocio-start-hours", &CLOCK_ICON,
                "Elige tu horario", "Indica a qué hora abres y qué días descansas.",
                Tone::Neutral, Some(|s| s.go_to(5)), t))
            .child(merchant_ui::shortcut("negocio-start-address", &MAP_PIN_ICON,
                "Revisa el punto de retiro", "Comprueba la dirección que verán tus clientes.",
                Tone::Neutral, Some(|s| s.go_to(6)), t));
        return panel_shell("panel-left", t).child(content.child(start));
    }
    let summary = merchant_ui::summary(
        "biz-kpis",
        [
            Metric { key: "biz-kpi-orders", eyebrow: "PEDIDOS", value: total,
                detail: order_note.into(), icon: &ORDERS_ICON },
            Metric { key: "biz-kpi-products", eyebrow: "PRODUCTOS",
                value: if catalog_unavailable { "—".into() } else { products.len().to_string() },
                detail: catalog_note.into(), icon: &PRODUCTS_ICON },
            Metric { key: "biz-kpi-available", eyebrow: "DISPONIBLES",
                value: if catalog_unavailable { "—".into() } else { available.to_string() },
                detail: if loaded { "De los cargados" } else { "Con existencias" }.into(), icon: &TAG_ICON },
            Metric { key: "biz-kpi-rating", eyebrow: "CALIFICACIÓN", value: rating,
                detail: ratings, icon: &STAR_ICON },
        ],
        t,
    );
    let workspace = row().w_full().flex_wrap().items_start().gap(merchant_ui::GRID_GAP)
        .child(col().grow(1.0).min_w(340.0).child(panel_orders_preview(s, &orders, t)))
        .child(col().grow(1.0).min_w(330.0).child(panel_catalog_preview(s, &products, online, t)));
    panel_shell("panel-left", t).child(content.child(summary).child(workspace))
}

fn business_banner(s: &State, idx: usize, b: &Business, has_products: bool, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business_large(idx));
    let address = if b.address.trim().is_empty() { &b.city } else { &b.address };
    let meta = format!("{} · {} min · {}", b.category, b.prep_minutes, address);
    let paused = merchant::business_paused(s);
    let mut thumbnail = el()
        .key("biz-banner-photo")
        .size(72.0, 72.0)
        .radius(crate::ui::CARD_RADIUS)
        .clip_rounded(crate::ui::CARD_RADIUS)
        .fill(t.control_strong)
        .center();
    thumbnail = if photo.is_some() {
        thumbnail.child(image_el(photo.as_ref(), t.control_strong))
    } else {
        thumbnail.child(icon(&crate::icons::STORE_ICON, 28.0).color(t.text_secondary))
    };
    let identity = col()
        .key("negocio-header")
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(row().child(merchant_ui::badge(
            if paused { "Pedidos pausados" } else { "Pedidos activos" },
            if paused { Tone::Warning } else { Tone::Success },
            t,
        )))
        .child(
            text(b.name.clone())
                .font(theme::PRODUCT_TITLE)
                .color(t.text)
                .truncate()
                .help_when_truncated(b.name.clone()),
        )
        .child(
            text(meta.clone())
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .truncate()
                .help_when_truncated(meta),
        );
    let mut actions = row()
        .key("biz-banner-overlay")
        .center_y()
        .gap(8.0)
        .child(merchant_ui::button(
            "biz-banner-edit",
            "Editar negocio",
            None,
            false,
            t,
            merchant::open_edit_business,
        ));
    if has_products {
        actions = actions.child(merchant_ui::button(
            "biz-banner-add", "Nuevo producto", Some(&crate::icons::PLUS_ICON), true, t,
            move |s| {
                s.disclosure.local_catalog = false;
                merchant::open_new(s, idx);
            },
        ));
    }
    row()
        .key("biz-banner")
        .w_full()
        .flex_wrap()
        .center_y()
        .gap(16.0)
        .child(
            row()
                .key("biz-banner-scrim")
                .grow(1.0)
                .min_w(280.0)
                .center_y()
                .gap(12.0)
                .child(thumbnail)
                .child(identity),
        )
        .child(actions)
}

const MERCHANT_PAGE: usize = 24;

fn open_catalog(s: &mut State, filter: ProductFilter) {
    merchant::reset_product_filters(s);
    s.disclosure.local_catalog = false;
    s.disclosure.product_filter = filter;
    s.go_to(2);
}

fn extend_products(s: &mut State, matches: usize) -> bool {
    if s.role != crate::Role::Negocio || s.selected != 2 {
        return false;
    }
    let query = crate::index::fold(s.disclosure.product_query.text.trim());
    let page = s.disclosure.product_page.as_ref().filter(|(term, _)| *term == query)
        .map_or(0, |(_, page)| *page);
    if (page + 1) * MERCHANT_PAGE < matches {
        s.disclosure.product_page = Some((query, page + 1));
        return true;
    }
    merchant::online_catalog(s) && !s.cloud.store.failed && crate::cloud::store::request_page(s, true)
}

fn product_filters(s: &State, products: &[&MerchantProduct], t: &Tokens) -> El {
    let filters = [
        (ProductFilter::All, "Todos", "all"),
        (ProductFilter::Available, "Disponibles", "available"),
        (ProductFilter::SoldOut, "Agotados", "sold-out"),
        (ProductFilter::Hidden, "Ocultos", "hidden"),
    ];
    let choices = filters.into_iter().map(|(filter, label, key)| {
        let count = products.iter().filter(|p| filter == ProductFilter::All || p.visibility() == filter).count();
        let copy = format!("{label}  {count}");
        crate::ui::choice_pill(format!("merchant-filter-{key}"), copy.clone(), copy,
            s.disclosure.product_filter == filter, t, move |state| {
                state.disclosure.product_filter = filter;
                state.disclosure.product_page = None;
                merchant::cancel_delete(state);
            })
    }).collect();
    crate::ui::choice_group("merchant-product-filters", "Filtrar productos", true, choices)
        .w_full().flex_wrap()
}

fn catalog_section(s: &State, products: &[&MerchantProduct], t: &Tokens) -> (El, usize) {
    let online = merchant::online_catalog(s);
    let query = crate::index::fold(s.disclosure.product_query.text.trim());
    let matches = |value: &str| query.is_empty() || crate::index::fold(value).contains(&query);
    let results: Vec<_> = products.iter().copied()
        .filter(|p| matches(&p.name) || matches(&p.category) || matches(&p.sku))
        .collect();
    let search = merchant_ui::list_search(
        "merchant-product-search", "merchant-clear-query",
        if online { "Buscar por nombre" } else { "Buscar por nombre, categoría o código" },
        &s.disclosure.product_query, |state| &mut state.disclosure.product_query,
        |state| {
            state.disclosure.product_query.replace_text("");
            state.disclosure.product_page = None;
            merchant::cancel_delete(state);
        }, t,
    );
    let mut body = col().key("mcatalog").w_full().gap(12.0)
        .child(row().key("mcatalog-header").w_full().child(search))
        .child(product_filters(s, &results, t));
    let filter = s.disclosure.product_filter;
    let filtered: Vec<_> = results.into_iter()
        .filter(|p| filter == ProductFilter::All || p.visibility() == filter).collect();
    let total = filtered.len();
    let page = s.disclosure.product_page.as_ref().filter(|(term, _)| term == &query)
        .map_or(0, |(_, page)| *page);
    let shown = ((page + 1) * MERCHANT_PAGE).min(total);
    let store = &s.cloud.store;
    let more = online && store.cursor.is_some();
    if total > 0 {
        let mut rows = col().key("mcatalog-local").w_full().gap(9.0);
        for product in filtered.iter().take(shown) {
            rows = rows.child(merchant::product_row(s, product, online, t));
        }
        body = body.child(rows);
    } else if !online || (!store.failed && !store.loading && !more) {
        let empty = products.is_empty();
        let action = (!empty).then(|| merchant_ui::button(
            "merchant-clear-filters", "Ver todos los productos", None, false, t, merchant::reset_product_filters,
        ));
        body = body.child(merchant_ui::empty_state(
            "mcatalog-empty", &PRODUCTS_ICON,
            if empty { "Tu catálogo está vacío" } else { "Sin coincidencias" },
            if empty { "Usa «Nuevo producto» para agregar el primero." }
                else { "Prueba con otro nombre o cambia el filtro." },
            action, t,
        ));
    }
    if online && store.failed {
        body = body.child(merchant_ui::shortcut(
            "merchant-retry", &crate::icons::ALERT_ICON, "No pudimos cargar los productos",
            "Volver a intentar", Tone::Warning, Some(|state| {
                crate::cloud::store::request_page(state, state.cloud.store.more);
            }), t,
        ));
    } else if online && store.loading {
        body = body.child(merchant_ui::info_note("Cargando productos…", t).key("merchant-loading"));
    } else if shown < total || more {
        body = body.child(col().key(format!("merchant-tail-{page}-{}", products.len())).w_full().child(merchant_ui::button(
            "merchant-next", "Ver más productos", None, false, t,
            move |s| { extend_products(s, total); },
        )).on_visible(move |s: &mut State, visible, _| {
            if visible && shown == total {
                extend_products(s, total);
            }
        }));
    }
    if page > 0 {
        body = body.child(crate::ui::button_tx(
            "merchant-prev", "Volver arriba", None, crate::ui::ButtonTone::Quiet,
            crate::ui::ButtonSize::Compact, None, t, |_, tx| {
                tx.scroll_to_instant("merchant-catalog-scroll", 0.0, 0.0);
            },
        ));
    }
    (body, total)
}

/// Negocio -> Productos. Server products never enter the local catalog overlay.
pub fn negocio_catalog_panel(s: &State, t: &Tokens) -> El {
    let Some(idx) = merchant::owned_business_index(s) else { return merchant::business_setup_panel(s, t); };
    let online = merchant::online_catalog(s);
    let products = merchant::products_for(s, idx, online);
    let (body, total) = catalog_section(s, &products, t);
    let mut content = merchant_ui::page_scroll("merchant-catalog-scroll")
        .on_scroll_tail_gap_if(260.0, move |s: &mut State, far| !far && extend_products(s, total))
        .child(merchant_ui::page_header(
            "merchant-catalog-header", "CATÁLOGO", "Productos",
            if online && s.cloud.store.cursor.is_some() {
                format!("{} productos cargados · Los cambios se guardan en tu tienda.", products.len())
            } else if online {
                "Los cambios se guardan en tu tienda en línea.".into()
            } else {
                "Estos productos solo se guardan en este equipo.".into()
            },
            Some(merchant::add_button("merchant-add-product-page", t, idx)), t,
        ));
    let mut options = row().w_full().center_y().flex_wrap().gap(8.0);
    if crate::cloud::owner_cloud_id(s).is_some() {
        let choices = [(false, "En línea", "online"), (true, "En este equipo", "local")]
            .into_iter().map(|(local, label, key)| {
                crate::ui::choice_pill(format!("merchant-source-{key}"), label, label, local == !online, t,
                    move |state| {
                        state.disclosure.local_catalog = local;
                        merchant::reset_product_filters(state);
                    })
            }).collect();
        options = options.child(crate::ui::choice_group(
            "merchant-sources", "Catálogo", true, choices,
        )).child(el().grow(1.0));
    }
    if online {
        if !s.cloud.store.loading {
            options = options.child(merchant_ui::button("merchant-refresh", "Actualizar", None, false, t,
                |state| {
                    if crate::cloud::store::request_page(state, false) {
                        state.disclosure.product_page = None;
                    }
                }));
        }
    } else {
        options = options.child(crate::ui::disclosure(
            "merchant-toggle-categories", "Gestionar categorías", s.disclosure.categories, t,
            |state| state.disclosure.categories = !state.disclosure.categories,
        ));
    }
    content = content.child(options);
    if !online && s.disclosure.categories {
        content = content.child(merchant::category_manager(s, idx, t));
    }
    panel_shell("panel-left", t).child(content.child(body))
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
    let Some(idx) = merchant::owned_business_index(s) else { return merchant::business_setup_panel(s, t); };
    let business = &catalog::businesses()[idx];
    let orders = business_orders(s);
    let mut units: i64 = 0;
    let mut revenue: i64 = 0;
    for order in &orders {
        for item in &order.items {
            if merchant::owns_product(s, item.product_idx)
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
            None,
            t,
        )
    } else {
        let mut list = col().key("mbiz-customers-orders").w_full().gap(12.0);
        for order in &orders {
            let stage = merchant::order_stage(s, &order.number);
            list = list.child(business_order_card(s, order, stage, t));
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

fn business_order_card(s: &State, order: &PlacedOrder, stage: u8, t: &Tokens) -> El {
    let products = catalog::products();
    let items: Vec<(u32, &Product, i64)> = order
        .items
        .iter()
        .filter_map(|item| {
            products
                .get(item.product_idx)
                .filter(|_| merchant::owns_product(s, item.product_idx))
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
    let zone = location::user_label(s);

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
                    eyebrow: "UBICACIÓN ACTUAL",
                    value: zone.clone(),
                    delta: "Definida por el usuario".to_string(),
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
            &zone,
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
            .focus_ring(2.0, 2.0, t.focus)
            .h(34.0)
            .px(12.0)
            .gap(6.0)
            .radius(17.0)
            .center_y()
            .fill(if tracked { t.accent_soft } else { t.panel })
            .border(1.0, if tracked { t.accent_border } else { t.control_border })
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
