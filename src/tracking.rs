//! Order tracking modal — status timeline, item summary, delivery and payment
//! for an order placed in this session.
//!
//! The modal opens while `State::order_tracking` holds an order number that
//! matches an entry in `State::orders`. Only the first stage is active because
//! no backend confirms later stages yet; the remaining steps stay muted and
//! describe what will happen next.

use rune::{El, LoopSpec, ScrollSpec, col, el, icon, row, text};

use crate::State;
use crate::catalog;
use crate::home::format_price;
use crate::icons::{COPY_ICON, STORE_ICON, TRUCK_ICON, X_ICON};
use crate::location;
use crate::shop::{Fulfillment, Payment, PlacedOrder};
use crate::theme::{self, Tokens};
use crate::toasts;
use crate::view::interactive;

/// Unique businesses in the order, sorted for a stable list.
fn order_businesses(order: &PlacedOrder) -> Vec<String> {
    let mut names: Vec<String> = order
        .items
        .iter()
        .filter_map(|item| catalog::products().get(item.product_idx).map(|p| p.business.clone()))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn close_button(t: &Tokens) -> El {
    interactive(
        el().key("tracking-close")
            .role("button")
            .label("Cerrar")
            .help("Cerrar")
            .help_keys(["Esc"])
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.order_tracking = None)
            .child(icon(&X_ICON, 15.0).color(t.text)),
    )
}

fn summary_row(
    key: &'static str,
    label: &'static str,
    value: String,
    strong: bool,
    t: &Tokens,
) -> El {
    row()
        .key(key)
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text(label)
                .font(if strong { theme::CARD_TITLE } else { theme::CAPTION })
                .color(if strong { t.text } else { t.text_secondary }),
        )
        .child(
            text(value)
                .font(if strong { theme::PRICE_LG } else { theme::PRICE })
                .color(t.text),
        )
}

fn done_button(t: &Tokens) -> El {
    interactive(
        row()
            .key("tracking-done")
            .role("button")
            .label("Cerrar")
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .default_button()
            .h(44.0)
            .px(18.0)
            .radius(22.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.order_tracking = None)
            .child(text("Cerrar").font(theme::BUTTON).color(t.text)),
    )
}

/// Join business names with the Spanish conjunction: `A`, `A y B`, `A, B y C`.
fn join_stores(stores: &[String]) -> String {
    match stores {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} y {last}", rest.join(", ")),
    }
}

/// Order tracking dialog for the order named by `State::order_tracking`.
pub fn detail_modal(s: &State, t: &Tokens) -> El {
    let Some(order) = s.order_tracking.as_deref().and_then(|number| {
        s.orders
            .iter()
            .find(|order| order.number.as_str() == number)
    }) else {
        return el().key("tracking-none");
    };

    let stores = order_businesses(order);
    let multi = stores.len() > 1;
    let store_list = join_stores(&stores);
    let delivery = order.fulfillment == Fulfillment::Delivery;

    // Header ----------------------------------------------------------------
    let header = row()
        .key("tracking-header")
        .w_full()
        .px(18.0)
        .py(14.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .key("tracking-heading")
                .gap(1.0)
                .child(
                    text(format!("Pedido {}", order.number))
                        .key("tracking-title")
                        .font(theme::SECTION_TITLE)
                        .color(t.text),
                ),
        )
        .child(
            row()
                .key("tracking-header-actions")
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .key("tracking-status")
                        .h(22.0)
                        .px(9.0)
                        .radius(11.0)
                        .center_y()
                        .fill(t.success_soft)
                        .child(text("Confirmado").font(theme::CHIP_SUB).color(t.success)),
                )
                .child(close_button(t)),
        );

    // 1. Timeline -----------------------------------------------------------
    let steps: [(&str, String); 4] = [
        (
            "Confirmado",
            if store_list.is_empty() {
                "Recibido por el negocio".to_string()
            } else {
                format!("Recibido por {store_list}")
            },
        ),
        (
            "Preparando",
            if multi {
                "Los negocios preparan tu pedido".to_string()
            } else {
                "El negocio prepara tu pedido".to_string()
            },
        ),
        (
            if delivery {
                "En camino"
            } else {
                "Listo para retirar"
            },
            if delivery {
                "El courier lo llevará a tu dirección".to_string()
            } else if multi {
                "Recógelo en cada negocio".to_string()
            } else {
                "Recógelo en el local del negocio".to_string()
            },
        ),
        (
            if delivery { "Entregado" } else { "Retirado" },
            if delivery {
                "Recibirás tu pedido en tu dirección".to_string()
            } else if multi {
                "Recogerás tu pedido en cada negocio".to_string()
            } else {
                "Recogerás tu pedido en el local".to_string()
            },
        ),
    ];

    let mut timeline_rows = col().key("tracking-steps").w_full().gap(0.0);
    for (idx, (title, caption)) in steps.iter().enumerate() {
        let active = idx == 0;
        let last = idx == steps.len() - 1;
        let dot = if active {
            el().key(format!("tracking-dot-{idx}"))
                .size(12.0, 12.0)
                .radius(6.0)
                .fill(t.accent)
                .center()
                .child(
                    el().key(format!("tracking-dot-halo-{idx}"))
                        .inert()
                        .absolute(-5.0, -5.0)
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .border(1.0, t.accent)
                        .border_layout()
                        .looping(LoopSpec::opacity(2.2, 0.0, 0.55, 0.85)),
                )
                .child(
                    el().key(format!("tracking-dot-core-{idx}"))
                        .size(4.0, 4.0)
                        .radius(2.0)
                        .fill(t.on_accent),
                )
        } else {
            el().key(format!("tracking-dot-{idx}"))
                .size(12.0, 12.0)
                .radius(6.0)
                .fill(t.text_secondary)
        };
        let mut rail = col()
            .key(format!("tracking-rail-{idx}"))
            .w(12.0)
            .center_y()
            .child(dot);
        if !last {
            rail = rail.child(
                el().key(format!("tracking-line-{idx}"))
                    .w(2.0)
                    .grow(1.0)
                    .radius(1.0)
                    .fill(t.text_secondary),
            );
        }
        let mut copy = col()
            .key(format!("tracking-step-copy-{idx}"))
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(title.to_string())
                    .font(theme::CARD_TITLE)
                    .color(if active { t.text } else { t.text_secondary }),
            )
            .child(
                text(caption.clone())
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .wrap(),
            );
        if !last {
            copy = copy.pb(14.0);
        }
        timeline_rows = timeline_rows.child(
            row()
                .key(format!("tracking-step-{idx}"))
                .w_full()
                .gap(12.0)
                .child(rail)
                .child(copy),
        );
    }

    let timeline_card = col()
        .key("tracking-timeline")
        .w_full()
        .padding(14.0)
        .gap(12.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(timeline_rows);

    // 2. Resumen ------------------------------------------------------------
    let mut items = col().key("tracking-items").w_full().gap(8.0);
    for (idx, item) in order.items.iter().enumerate() {
        let name = catalog::products().get(item.product_idx).map_or_else(|| "Producto no disponible".to_owned(), |p| p.name.clone());
        let mut info = col()
            .key("tracking-item-info")
            .grow(1.0)
            .min_w(0.0)
            .gap(1.0)
            .child(
                text(format!("{} × {}", item.qty, name))
                    .font(theme::BODY)
                    .color(t.text)
                    .truncate(),
            );
        if !item.choices.is_empty() {
            let choices = item
                .choices
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            info = info.child(
                text(choices)
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary)
                    .truncate(),
            );
        }
        items = items.child(
            row()
                .key(format!("tracking-item-{idx}"))
                .w_full()
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(info)
                .child(
                    text(format_price(item.unit_price * item.qty as i64))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        );
    }

    let summary_card = col()
        .key("tracking-summary")
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text("Resumen").font(theme::PANEL_TITLE).color(t.text))
        .child(items)
        .child(
            el().key("tracking-summary-divider")
                .w_full()
                .h(1.0)
                .fill(t.panel_border),
        )
        .child(summary_row(
            "tracking-subtotal",
            "Subtotal",
            format_price(order.subtotal),
            false,
            t,
        ))
        .child(summary_row(
            "tracking-delivery-fee",
            "Envío",
            if order.fulfillment == Fulfillment::Delivery {
                format_price(order.fee)
            } else {
                "—".to_string()
            },
            false,
            t,
        ))
        .child(summary_row(
            "tracking-service-fee",
            "Servicio de plataforma",
            format_price(order.service_fee),
            false,
            t,
        ))
        .child(
            el().key("tracking-total-divider")
                .w_full()
                .h(1.0)
                .fill(t.panel_border),
        )
        .child(summary_row(
            "tracking-total",
            "Total",
            format_price(order.total),
            true,
            t,
        ));

    // 3. Entrega ------------------------------------------------------------
    let mut delivery_card = col()
        .key("tracking-delivery")
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .key("tracking-delivery-head")
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Entrega").font(theme::PANEL_TITLE).color(t.text))
                .child(
                    row()
                        .key("tracking-fulfillment")
                        .h(22.0)
                        .px(8.0)
                        .radius(11.0)
                        .center_y()
                        .gap(4.0)
                        .fill(t.control_strong)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            icon(if delivery { &TRUCK_ICON } else { &STORE_ICON }, 13.0)
                                .color(t.text_secondary),
                        )
                        .child(
                            text(order.fulfillment.label())
                                .font(theme::CHIP_SUB)
                                .color(t.text),
                        ),
                ),
        );

    if delivery {
        let address = order.address.trim();
        let address_missing = address.is_empty();
        delivery_card = delivery_card.child(
            col()
                .key("tracking-address")
                .w_full()
                .gap(2.0)
                .child(
                    text("Dirección")
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                )
                .child(
                    text(if address_missing {
                        "Sin dirección registrada".to_string()
                    } else {
                        address.to_string()
                    })
                    .font(theme::BODY)
                    .color(if address_missing {
                        t.text_secondary
                    } else {
                        t.text
                    })
                    .wrap(),
                ),
        );
    }

    delivery_card = delivery_card.child(
        col()
            .key("tracking-businesses")
            .w_full()
            .gap(2.0)
            .child(
                text(if stores.len() == 1 {
                    "Negocio"
                } else {
                    "Negocios"
                })
                .font(theme::CAPTION)
                .color(t.text_secondary),
            )
            .child(
                text(if store_list.is_empty() {
                    "Sin negocio registrado".to_string()
                } else {
                    store_list.clone()
                })
                .font(theme::BODY)
                .color(if store_list.is_empty() {
                    t.text_secondary
                } else {
                    t.text
                })
                .wrap(),
            ),
    );

    if delivery {
        delivery_card = delivery_card.child(location::map_panel(s, t, true));
    }

    // 4. Pago ---------------------------------------------------------------
    let payment_label = order.payment.label();
    let payment_note = order.payment_note.trim();
    let mut payment_card = col()
        .key("tracking-payment")
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .key("tracking-payment-head")
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Pago").font(theme::PANEL_TITLE).color(t.text))
                .child(
                    row()
                        .key("tracking-payment-method")
                        .h(22.0)
                        .px(8.0)
                        .radius(11.0)
                        .center_y()
                        .fill(t.control_strong)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(text(payment_label).font(theme::CHIP_SUB).color(t.text)),
                ),
        );

    if !payment_note.is_empty() && payment_note != payment_label {
        payment_card = payment_card.child(
            text(payment_note.to_string())
                .key("tracking-payment-note")
                .font(theme::BODY)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    if order.payment == Payment::Sinpe {
        payment_card = payment_card.child(
            text("El negocio confirmará el pago al aceptar el pedido.")
                .key("tracking-payment-caption")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        );
    }

    // Body ------------------------------------------------------------------
    let body = col()
        .key("tracking-body")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .px(18.0)
        .pb(32.0)
        .gap(12.0)
        .child(timeline_card)
        .child(summary_card)
        .child(delivery_card)
        .child(payment_card);

    // Footer ----------------------------------------------------------------
    let footer = row()
        .key("tracking-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.panel_border)
        .center_y()
        .justify_between()
        .child(
            text("Guardado en esta sesión")
                .key("tracking-saved")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        )
        .child(
            row().center_y().gap(8.0)
                .child({
                    let number = order.number.clone();
                    interactive(
                        row().key("tracking-copy")
                            .role("button")
                            .label("Copiar número de pedido")
                            .focusable(true)
                            .press_on_return()
                            .focus_ring(2.0, 2.0, t.focus)
                            .h(40.0)
                            .px(14.0)
                            .gap(6.0)
                            .radius(20.0)
                            .center_y()
                            .fill(t.control)
                            .border(1.0, t.panel_border)
                            .border_layout()
                            .hover(t.hover)
                            .hover_fill(t.control_strong)
                            .press(t.press)
                            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                                tx.copy(number.clone());
                                toasts::push(
                                    state,
                                    tx,
                                    "Número copiado",
                                    toasts::ToastKind::Success,
                                );
                            })
                            .child(icon(&COPY_ICON, 14.0).color(t.text_secondary))
                            .child(
                                text("Copiar número")
                                    .font(theme::TAB_LABEL)
                                    .color(t.text),
                            ),
                    )
                })
                .child(done_button(t)),
        );

    let dialog = col()
        .key("tracking-dialog")
        .role("dialog")
        .label(format!("Seguimiento del pedido {}", order.number))
        .w(640.0)
        .h(600.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 44.0, theme::shadow(t))
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| state.order_tracking = None)
        .on_escape(|state: &mut State, _tx: &mut rune::Tx| state.order_tracking = None)
        .child(header)
        .child(body)
        .child(footer);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(dialog)
}
