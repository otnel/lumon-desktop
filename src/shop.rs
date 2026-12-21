//! Commerce flow — product virtual window, cart, checkout and orders.
//!
//! Flow: view product → select options → add to cart → choose pickup or
//! express delivery (OpenStreetMap) → choose payment (SINPE Móvil, cash;
//! card shown but disabled) → confirm → see the order.

use rune::{
    Align, El, ScrollSpec, SurfaceFit, TextEdit, col, el, icon, row, text, text_input,
};

use crate::catalog::{self, OptionGroup, Product};
use crate::home::format_price;
use crate::icons::{
    BAG_ICON, CHECK_ICON, HEART_ICON, MINUS_ICON, PLUS_ICON, REPEAT_ICON, X_ICON,
};
use crate::location;
use crate::theme::{self, Tokens};
use crate::toasts;
use crate::view::{interactive, panel_shell};
use crate::State;

const DELIVERY_FEE: i64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Cart,
    Fulfillment,
    Payment,
    Review,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fulfillment {
    Pickup,
    Delivery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payment {
    Sinpe,
    Cash,
}

impl Fulfillment {
    pub fn label(self) -> &'static str {
        match self {
            Fulfillment::Pickup => "Recoger en el local",
            Fulfillment::Delivery => "Delivery express",
        }
    }
}

impl Payment {
    pub fn label(self) -> &'static str {
        match self {
            Payment::Sinpe => "SINPE Móvil",
            Payment::Cash => "Efectivo",
        }
    }
}

/// Open product virtual window (modal) — selection state per option group.
pub struct ProductView {
    pub idx: usize,
    pub qty: u32,
    pub selection: Vec<Vec<bool>>,
}

impl ProductView {
    pub fn new(idx: usize) -> Self {
        let product = &catalog::PRODUCTS[idx];
        let selection = product
            .options
            .iter()
            .map(|g| vec![false; g.choices.len()])
            .collect();
        Self {
            idx,
            qty: 1,
            selection,
        }
    }

    pub fn unit_price(&self, product: &Product) -> i64 {
        let mut total = product.price;
        for (gi, group) in product.options.iter().enumerate() {
            for (ci, choice) in group.choices.iter().enumerate() {
                if self.selection.get(gi).and_then(|s| s.get(ci)).copied().unwrap_or(false) {
                    total += choice.delta;
                }
            }
        }
        total
    }

    pub fn valid(&self, product: &Product) -> bool {
        product.options.iter().enumerate().all(|(gi, group)| {
            !group.required
                || self
                    .selection
                    .get(gi)
                    .is_some_and(|s| s.iter().any(|on| *on))
        })
    }

    pub fn choices(&self, product: &Product) -> Vec<(String, i64)> {
        let mut out = Vec::new();
        for (gi, group) in product.options.iter().enumerate() {
            for (ci, choice) in group.choices.iter().enumerate() {
                if self.selection.get(gi).and_then(|s| s.get(ci)).copied().unwrap_or(false) {
                    out.push((choice.name.to_string(), choice.delta));
                }
            }
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct CartItem {
    pub product_idx: usize,
    pub qty: u32,
    pub choices: Vec<(String, i64)>,
    pub unit_price: i64,
}

#[derive(Clone, Debug)]
pub struct PlacedOrder {
    pub number: String,
    pub items: Vec<CartItem>,
    pub fulfillment: Fulfillment,
    pub payment: Payment,
    pub address: String,
    pub payment_note: String,
    pub subtotal: i64,
    pub fee: i64,
    pub total: i64,
}

pub struct Flow {
    pub step: Step,
    pub fulfillment: Fulfillment,
    pub payment: Payment,
    pub address: TextEdit,
    pub sinpe_name: TextEdit,
    pub sinpe_phone: TextEdit,
    pub sinpe_ref: TextEdit,
    pub order: Option<PlacedOrder>,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            step: Step::Cart,
            fulfillment: Fulfillment::Pickup,
            payment: Payment::Sinpe,
            address: TextEdit::default(),
            sinpe_name: TextEdit::default(),
            sinpe_phone: TextEdit::default(),
            sinpe_ref: TextEdit::default(),
            order: None,
        }
    }
}

pub fn cart_count(s: &State) -> u32 {
    s.cart.iter().map(|i| i.qty).sum()
}

pub fn cart_subtotal(s: &State) -> i64 {
    s.cart.iter().map(|i| i.unit_price * i.qty as i64).sum()
}

/// Titlebar capsule: opens the cart/checkout flow.
pub fn cart_button(s: &State, t: &Tokens) -> El {
    let count = cart_count(s);
    let label = format!("Carrito, {count} artículos");
    let mut button = interactive(
        row().key("cart-button")
            .role("button")
            .label(label)
            .help("Ver carrito")
            .focusable(true)
            .no_window_drag()
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .radius(15.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.flow = Some(Flow::default());
            })
            .child(icon(&BAG_ICON, 15.0).color(t.text))
            .child(text("Carrito").font(theme::NAV_LABEL).color(t.text)),
    );
    if count > 0 {
        button = button.child(
            row()
                .key("cart-count")
                .h(18.0)
                .px(6.0)
                .radius(9.0)
                .center_y()
                .fill(t.accent)
                .child(
                    text(format!("{count}"))
                        .font(theme::CHIP_SUB)
                        .color(t.on_accent),
                ),
        );
    }
    button
}

fn photo_el(img: Option<&rune::Image>, t: &Tokens) -> El {
    match img {
        Some(image) => el()
            .key("photo")
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => el().key("photo").w_full().h_full().fill(t.control_strong),
    }
}

fn close_button(key: &'static str, t: &Tokens) -> El {
    interactive(
        el().key(key)
            .role("button")
            .label("Cerrar")
            .focusable(true)
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .child(icon(&X_ICON, 15.0).color(t.text)),
    )
}

fn primary_button(label: &str, t: &Tokens) -> El {
    interactive(
        row().role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(20.0)
            .radius(22.0)
            .center_y()
            .fill(t.accent)
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .child(text(label.to_string()).font(theme::BUTTON).color(t.on_accent)),
    )
}

fn secondary_button(label: &str, t: &Tokens) -> El {
    interactive(
        row().role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(18.0)
            .radius(22.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .child(text(label.to_string()).font(theme::BUTTON).color(t.text)),
    )
}

fn stepper(
    key: String,
    qty: u32,
    t: &Tokens,
    on_minus: impl Fn(&mut State) + 'static,
    on_plus: impl Fn(&mut State) + 'static,
) -> El {
    let minus = interactive(
        el().key(format!("{key}-minus"))
            .role("button")
            .label("Quitar uno")
            .focusable(true)
            .size(26.0, 26.0)
            .radius(13.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(on_minus)
            .child(icon(&MINUS_ICON, 13.0).color(t.text)),
    );
    let plus = interactive(
        el().key(format!("{key}-plus"))
            .role("button")
            .label("Agregar uno")
            .focusable(true)
            .size(26.0, 26.0)
            .radius(13.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(on_plus)
            .child(icon(&PLUS_ICON, 13.0).color(t.text)),
    );
    row()
        .key(key)
        .h(32.0)
        .px(3.0)
        .gap(8.0)
        .radius(16.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(minus)
        .child(
            text(format!("{qty}"))
                .font(theme::CARD_TITLE)
                .color(t.text),
        )
        .child(plus)
}

fn option_pill(
    key: String,
    label: String,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row().key(key)
            .role("button")
            .label(label.clone())
            .checked(selected)
            .focusable(true)
            .h(32.0)
            .px(12.0)
            .radius(16.0)
            .center_y()
            .fill(if selected { t.accent } else { t.control })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected { t.accent_hover } else { t.control_strong })
            .on_press(on_press)
            .child(
                text(label)
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.on_accent } else { t.text }),
            ),
    )
}

/// Virtual window showing a product: photo, description, bundled options,
/// quantity and add-to-cart.
pub fn product_modal(s: &State, t: &Tokens) -> El {
    let Some(view) = s.product_view.as_ref() else {
        return el().key("product-modal-none");
    };
    let product = &catalog::PRODUCTS[view.idx];
    let photo = s.photos.as_ref().and_then(|p| p.product(view.idx));
    let unit = view.unit_price(product);
    let valid = view.valid(product);

    let mut info = col()
        .key("product-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(12.0)
        .child(
            text(product.name)
                .key("product-name")
                .font(theme::PRODUCT_TITLE)
                .color(t.text)
                .wrap(),
        )
        .child(
            text(format!("{} · {}", product.business, "Limón"))
                .font(theme::CAPTION)
                .color(t.text_secondary),
        )
        .child(
            row().w_full().flex_wrap().gap(6.0).center_y()
                .child(
                    row().h(22.0).px(8.0).radius(11.0).center_y()
                        .fill(t.accent_soft)
                        .child(
                            text(product.category.to_string())
                                .font(theme::CHIP_SUB)
                                .color(t.accent_text),
                        ),
                )
                .child(
                    row().h(22.0).px(8.0).radius(11.0).center_y()
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(format!(
                                "{} opciones · {} min",
                                product.options.iter().map(|g| g.choices.len()).sum::<usize>(),
                                catalog::BUSINESSES
                                    .iter()
                                    .find(|b| b.name == product.business)
                                    .map(|b| b.prep_minutes)
                                    .unwrap_or(25)
                            ))
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                        ),
                ),
        );
    if !product.description.is_empty() {
        info = info.child(
            text(product.description)
                .key("product-description")
                .font(theme::BODY)
                .color(t.text_secondary)
                .wrap(),
        );
    }

    for (gi, group) in product.options.iter().enumerate() {
        let mut header = row().key(format!("og-head-{gi}")).gap(8.0).center_y().child(
            text(group.name)
                .font(theme::CARD_TITLE)
                .color(t.text),
        );
        if group.required {
            header = header.child(
                row()
                    .h(18.0)
                    .px(6.0)
                    .radius(9.0)
                    .center_y()
                    .fill(t.control_strong)
                    .child(text("Obligatorio").font(theme::CHIP_SUB).color(t.text)),
            );
        } else if group.multi {
            header = header.child(
                text(format!("Hasta {}", group.max.max(1)))
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            );
        }
        let mut choices = row()
            .key(format!("og-{gi}"))
            .w_full()
            .flex_wrap()
            .gap(6.0);
        for (ci, choice) in group.choices.iter().enumerate() {
            let selected = view
                .selection
                .get(gi)
                .and_then(|s| s.get(ci))
                .copied()
                .unwrap_or(false);
            let label = if choice.delta > 0 {
                format!("{} +{}", choice.name, format_price(choice.delta))
            } else {
                choice.name.to_string()
            };
            choices = choices.child(option_pill(
                format!("opt-{gi}-{ci}"),
                label,
                selected,
                t,
                move |state: &mut State| {
                    let Some(view) = state.product_view.as_mut() else { return };
                    let groups = &catalog::PRODUCTS[view.idx].options;
                    let group: &OptionGroup = &groups[gi];
                    if group.multi {
                        let max = group.max.max(1);
                        let already = view.selection[gi][ci];
                        if already {
                            view.selection[gi][ci] = false;
                        } else if view.selection[gi].iter().filter(|on| **on).count() < max {
                            view.selection[gi][ci] = true;
                        }
                    } else {
                        for i in 0..view.selection[gi].len() {
                            view.selection[gi][i] = i == ci;
                        }
                    }
                },
            ));
        }
        info = info.child(col().key(format!("og-wrap-{gi}")).w_full().gap(6.0).child(header).child(choices));
    }

    let qty = stepper(
        "pv-qty".to_string(),
        view.qty,
        t,
        |state: &mut State| {
            if let Some(view) = state.product_view.as_mut() {
                view.qty = view.qty.saturating_sub(1).max(1);
            }
        },
        |state: &mut State| {
            if let Some(view) = state.product_view.as_mut() {
                view.qty = (view.qty + 1).min(99);
            }
        },
    );
    info = info.child(
        row().key("pv-qty-row").w_full().center_y().justify_between().child(
            text("Cantidad")
                .font(theme::CARD_TITLE)
                .color(t.text),
        ).child(qty),
    );

    let total = unit * view.qty as i64;
    let options_delta: i64 = view
        .choices(product)
        .iter()
        .map(|(_, delta)| *delta)
        .filter(|delta| *delta > 0)
        .sum();
    let mut total_col = col()
        .gap(0.0)
        .child(text("Total").font(theme::CAPTION).color(t.text_secondary))
        .child(text(format_price(total)).font(theme::PRICE_LG).color(t.text));
    if options_delta > 0 {
        total_col = total_col.child(
            text(format!("Incluye opciones +{}", format_price(options_delta)))
                .key("options-delta")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );
    }
    let footer = row()
        .key("product-footer")
        .w_full()
        .px(18.0)
        .pt(8.0)
        .pb(16.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(total_col);
    let footer = if valid {
        footer.child(primary_button("Agregar al carrito", t).key("add-to-cart").on_press(
            |state: &mut State, tx: &mut rune::Tx| {
                if let Some(view) = state.product_view.take() {
                    let product = &catalog::PRODUCTS[view.idx];
                    let choices = view.choices(product);
                    let unit = view.unit_price(product);
                    state.cart.push(CartItem {
                        product_idx: view.idx,
                        qty: view.qty,
                        choices,
                        unit_price: unit,
                    });
                    toasts::push(state, tx, "Agregado al carrito", toasts::ToastKind::Success);
                }
            },
        ))
    } else {
        footer.child(
            row()
                .key("add-to-cart-disabled")
                .h(44.0)
                .px(20.0)
                .radius(22.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text("Elige una opción")
                        .font(theme::BUTTON)
                        .color(t.text_secondary),
                ),
        )
    };

    let is_fav = s.favorites.contains(&view.idx);
    let fav_label = if is_fav {
        "Quitar de favoritos"
    } else {
        "Agregar a favoritos"
    };
    let fav = interactive(
        el().key("product-fav")
            .role("button")
            .label(fav_label)
            .checked(is_fav)
            .focusable(true)
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(if is_fav { t.accent_soft } else { t.control })
            .border(1.0, if is_fav { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                let Some(view) = state.product_view.as_ref() else { return };
                let idx = view.idx;
                if let Some(pos) = state.favorites.iter().position(|f| *f == idx) {
                    state.favorites.remove(pos);
                    toasts::push(state, tx, "Quitado de favoritos", toasts::ToastKind::Info);
                } else {
                    state.favorites.push(idx);
                    toasts::push(state, tx, "Guardado en favoritos", toasts::ToastKind::Success);
                }
            })
            .child(icon(&HEART_ICON, 15.0).color(if is_fav { t.danger } else { t.text_secondary })),
    );

    let close = close_button("product-close", t).on_press(|state: &mut State| {
        state.product_view = None;
    });

    let dialog = row()
        .key("product-dialog")
        .role("dialog")
        .label("Ventana de producto")
        .w(760.0)
        .h(520.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| state.product_view = None)
        .child(
            el().key("product-photo")
                .w_frac(0.42)
                .h_full()
                .child(photo_el(photo, t)),
        )
        .child(
            col()
                .key("product-pane")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .child(
                    row()
                        .key("product-head")
                        .w_full()
                        .h(56.0)
                        .px(18.0)
                        .center_y()
                        .justify_between()
                        .child(
                            col().gap(0.0)
                                .child(
                                    text(product.category.to_uppercase())
                                        .font(theme::EYEBROW)
                                        .color(t.text_secondary),
                                )
                                .child(
                                    text(product.business)
                                        .font(theme::CAPTION)
                                        .color(t.text),
                                ),
                        )
                        .child(row().gap(6.0).center_y().child(fav).child(close)),
                )
                .child(
                    col().key("product-scroll-wrap").grow(1.0).min_h(0.0).w_full().px(18.0).child(info),
                )
                .child(footer),
        );

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(dialog)
}

fn step_title(flow: &Flow) -> (&'static str, &'static str) {
    match flow.step {
        Step::Cart => ("PASO 1 DE 4", "Tu carrito"),
        Step::Fulfillment => ("PASO 2 DE 4", "Entrega"),
        Step::Payment => ("PASO 3 DE 4", "Pago"),
        Step::Review => ("PASO 4 DE 4", "Confirmar pedido"),
        Step::Done => ("LISTO", "Pedido confirmado"),
    }
}

/// Cart → fulfillment (pickup / express delivery + OpenStreetMap) → payment
/// (SINPE Móvil, cash; card disabled) → review → confirmation.
pub fn checkout_modal(s: &State, t: &Tokens) -> El {
    let Some(flow) = s.flow.as_ref() else {
        return el().key("checkout-modal-none");
    };
    let (eyebrow, title) = step_title(flow);
    let current = match flow.step {
        Step::Cart => 0usize,
        Step::Fulfillment => 1,
        Step::Payment => 2,
        Step::Review => 3,
        Step::Done => 4,
    };

    let header = row()
        .key("flow-header")
        .w_full()
        .h(62.0)
        .px(18.0)
        .center_y()
        .justify_between()
        .child(
            col().gap(1.0)
                .child(text(eyebrow).font(theme::EYEBROW).color(t.text_secondary))
                .child(text(title).font(theme::SECTION_TITLE).color(t.text)),
        )
        .child(close_button("flow-close", t).on_press(|state: &mut State| {
            state.flow = None;
        }));

    let mut progress = row()
        .key("flow-progress")
        .w_full()
        .px(18.0)
        .pb(6.0)
        .gap(4.0);
    for i in 0..4 {
        progress = progress.child(
            el().key(format!("step-{i}"))
                .grow(1.0)
                .h(4.0)
                .radius(2.0)
                .fill(if i <= current { t.accent } else { t.control_strong }),
        );
    }

    let (body, footer) = match flow.step {
        Step::Cart => cart_step(s, t),
        Step::Fulfillment => fulfillment_step(s, flow, t),
        Step::Payment => payment_step(s, flow, t),
        Step::Review => review_step(s, flow, t),
        Step::Done => done_step(s, flow, t),
    };

    let dialog = col()
        .key("flow-dialog")
        .role("dialog")
        .label(title)
        .w(640.0)
        .h(560.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| state.flow = None)
        .child(header)
        .child(progress)
        .child(
            col().key("flow-body-wrap").grow(1.0).min_h(0.0).w_full().px(18.0).child(body),
        )
        .child(footer);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(dialog)
}

fn cart_step(s: &State, t: &Tokens) -> (El, El) {
    let body = if s.cart.is_empty() {
        col()
            .key("cart-empty")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .center()
            .gap(8.0)
            .child(icon(&BAG_ICON, 34.0).color(t.brand))
            .child(text("Tu carrito está vacío").font(theme::PANEL_TITLE).color(t.text))
            .child(
                text("Explora los productos del home y agrega lo que quieras.")
                    .font(theme::BODY)
                    .color(t.text_secondary),
            )
    } else {
        let mut list = col()
            .key("cart-list")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .gap(8.0);
        for (idx, item) in s.cart.iter().enumerate() {
            let product = &catalog::PRODUCTS[item.product_idx];
            let photo = s.photos.as_ref().and_then(|p| p.product(item.product_idx));
            let choices = item
                .choices
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            let mut info = col()
                .key("cart-item-info")
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(product.name)
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(format!("{} · {}", product.business, format_price(item.unit_price)))
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                );
            if !choices.is_empty() {
                info = info.child(
                    text(choices)
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .truncate(),
                );
            }
            let stepper = stepper(
                format!("cart-qty-{idx}"),
                item.qty,
                t,
                move |state: &mut State| {
                    if let Some(item) = state.cart.get_mut(idx) {
                        item.qty = item.qty.saturating_sub(1).max(1);
                    }
                },
                move |state: &mut State| {
                    if let Some(item) = state.cart.get_mut(idx) {
                        item.qty = (item.qty + 1).min(99);
                    }
                },
            );
            let remove = interactive(
                el().key(format!("cart-remove-{idx}"))
                    .role("button")
                    .label(format!("Quitar {}", product.name))
                    .focusable(true)
                    .h(26.0)
                    .px(8.0)
                    .radius(13.0)
                    .center_y()
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                        if idx < state.cart.len() {
                            state.cart.remove(idx);
                            toasts::push(state, tx, "Producto quitado", toasts::ToastKind::Info);
                        }
                    })
                    .child(text("Quitar").font(theme::CHIP_SUB).color(t.text_secondary)),
            );
            list = list.child(
                row().key(format!("cart-item-{idx}"))
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .center_y()
                    .child(
                        el().key("thumb")
                            .size(52.0, 52.0)
                            .radius(12.0)
                            .clip_rounded(12.0)
                            .fill(t.control_strong)
                            .child(photo_el(photo, t)),
                    )
                    .child(info)
                    .child(
                        col().key("cart-item-actions").gap(6.0).center_y()
                            .child(stepper)
                            .child(remove),
                    )
                    .child(
                        text(format_price(item.unit_price * item.qty as i64))
                            .font(theme::PRICE)
                            .color(t.text),
                    ),
            );
        }
        list
    };

    let subtotal = cart_subtotal(s);
    let footer = row()
        .key("cart-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            col().gap(0.0)
                .child(text("Subtotal").font(theme::CAPTION).color(t.text_secondary))
                .child(text(format_price(subtotal)).font(theme::PRICE_LG).color(t.text)),
        );
    let footer = if s.cart.is_empty() {
        footer.child(secondary_button("Cerrar", t).key("cart-close").on_press(|state: &mut State| {
            state.flow = None;
        }))
    } else {
        footer.child(primary_button("Continuar", t).key("cart-next").on_press(
            |state: &mut State| {
                if let Some(flow) = state.flow.as_mut() {
                    flow.step = Step::Fulfillment;
                }
            },
        ))
    };
    (body, footer)
}

fn field_capsule(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    t: &Tokens,
    edit: &TextEdit,
    bind: fn(&mut State) -> Option<&mut TextEdit>,
) -> El {
    row()
        .key(key)
        .w_full()
        .h(44.0)
        .radius(22.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .px(14.0)
        .center_y()
        .child(
            text_input(edit, theme::BODY)
                .key("input")
                .label(label)
                .placeholder(placeholder, t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(38.0)
                .on_edit_opt(bind),
        )
}

fn fulfillment_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let pickup_active = flow.fulfillment == Fulfillment::Pickup;
    let delivery_active = flow.fulfillment == Fulfillment::Delivery;
    let segmented = row()
        .key("fulfillment-pills")
        .w_full()
        .gap(8.0)
        .child(option_pill(
            "ful-pickup".to_string(),
            Fulfillment::Pickup.label().to_string(),
            pickup_active,
            t,
            |state: &mut State| {
                if let Some(flow) = state.flow.as_mut() {
                    flow.fulfillment = Fulfillment::Pickup;
                }
            },
        ))
        .child(option_pill(
            "ful-delivery".to_string(),
            Fulfillment::Delivery.label().to_string(),
            delivery_active,
            t,
            |state: &mut State| {
                if let Some(flow) = state.flow.as_mut() {
                    flow.fulfillment = Fulfillment::Delivery;
                }
            },
        ));

    let mut body = col()
        .key("fulfillment-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(10.0)
        .child(segmented);

    if delivery_active {
        body = body
            .child(
                text("Dirección de entrega")
                    .font(theme::CARD_TITLE)
                    .color(t.text),
            )
            .child(field_capsule(
                "address-field",
                "Dirección de entrega",
                "Provincia, cantón, señas…",
                t,
                &flow.address,
                |state| state.flow.as_mut().map(|f| &mut f.address),
            ))
            .child(text("Zona de entrega").font(theme::CARD_TITLE).color(t.text))
            .child(location::zones_row(s, t))
            .child(location::map_panel(s, t, true))
            .child(
                text(format!("Delivery express · Tarifa {}", format_price(DELIVERY_FEE)))
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            );
    } else {
        let mut names: Vec<&str> = s
            .cart
            .iter()
            .map(|i| catalog::PRODUCTS[i.product_idx].business)
            .collect();
        names.sort_unstable();
        names.dedup();
        let list = names.join(", ");
        body = body
            .child(
                col().key("pickup-card")
                    .w_full()
                    .padding(14.0)
                    .gap(4.0)
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text("Recogerás tu pedido en")
                            .font(theme::CAPTION)
                            .color(t.text_secondary),
                    )
                    .child(text(list).font(theme::CARD_TITLE).color(t.text).wrap())
                    .child(
                        text("El negocio confirma el horario de retiro al aceptar el pedido.")
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .wrap(),
                    ),
            );
    }

    let footer = row()
        .key("fulfillment-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(secondary_button("Atrás", t).key("ful-back").on_press(|state: &mut State| {
            if let Some(flow) = state.flow.as_mut() {
                flow.step = Step::Cart;
            }
        }))
        .child(primary_button("Continuar", t).key("ful-next").on_press(
            |state: &mut State| {
                if let Some(flow) = state.flow.as_mut() {
                    flow.step = Step::Payment;
                }
            },
        ));
    (body, footer)
}

fn payment_step(_s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let sinpe_active = flow.payment == Payment::Sinpe;
    let cash_active = flow.payment == Payment::Cash;

    let card_disabled = row()
        .key("pay-card-disabled")
        .h(32.0)
        .px(12.0)
        .gap(8.0)
        .radius(16.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text("Tarjeta")
                .font(theme::TAB_LABEL)
                .color(t.text_secondary),
        )
        .child(
            row()
                .h(18.0)
                .px(6.0)
                .radius(9.0)
                .center_y()
                .fill(t.control_strong)
                .child(text("Próximamente").font(theme::CHIP_SUB).color(t.text_secondary)),
        );

    let mut body = col()
        .key("payment-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(10.0)
        .child(
            row().key("payment-pills").w_full().flex_wrap().gap(8.0)
                .child(option_pill(
                    "pay-sinpe".to_string(),
                    Payment::Sinpe.label().to_string(),
                    sinpe_active,
                    t,
                    |state: &mut State| {
                        if let Some(flow) = state.flow.as_mut() {
                            flow.payment = Payment::Sinpe;
                        }
                    },
                ))
                .child(option_pill(
                    "pay-cash".to_string(),
                    Payment::Cash.label().to_string(),
                    cash_active,
                    t,
                    |state: &mut State| {
                        if let Some(flow) = state.flow.as_mut() {
                            flow.payment = Payment::Cash;
                        }
                    },
                ))
                .child(card_disabled),
        );

    if sinpe_active {
        body = body
            .child(
                text("Datos para SINPE Móvil")
                    .font(theme::CARD_TITLE)
                    .color(t.text),
            )
            .child(field_capsule(
                "sinpe-name",
                "Nombre en SINPE",
                "Nombre de quien envía",
                t,
                &flow.sinpe_name,
                |state| state.flow.as_mut().map(|f| &mut f.sinpe_name),
            ))
            .child(field_capsule(
                "sinpe-phone",
                "Teléfono SINPE",
                "8888 8888",
                t,
                &flow.sinpe_phone,
                |state| state.flow.as_mut().map(|f| &mut f.sinpe_phone),
            ))
            .child(field_capsule(
                "sinpe-ref",
                "Referencia o comprobante",
                "Número de comprobante",
                t,
                &flow.sinpe_ref,
                |state| state.flow.as_mut().map(|f| &mut f.sinpe_ref),
            ))
            .child(
                text("Al confirmar te mostramos los datos SINPE del negocio para completar el pago.")
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .wrap(),
            );
    } else {
        body = body.child(
            col().key("cash-note")
                .w_full()
                .padding(14.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text("Pagas en efectivo al retirar o al recibir tu pedido.")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    }

    let footer = row()
        .key("payment-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(secondary_button("Atrás", t).key("pay-back").on_press(|state: &mut State| {
            if let Some(flow) = state.flow.as_mut() {
                flow.step = Step::Fulfillment;
            }
        }))
        .child(primary_button("Revisar pedido", t).key("pay-next").on_press(
            |state: &mut State| {
                if let Some(flow) = state.flow.as_mut() {
                    flow.step = Step::Review;
                }
            },
        ));
    (body, footer)
}

fn payment_summary(flow: &Flow) -> String {
    match flow.payment {
        Payment::Sinpe => {
            let name = flow.sinpe_name.text.trim();
            let phone = flow.sinpe_phone.text.trim();
            if name.is_empty() && phone.is_empty() {
                "SINPE Móvil".to_string()
            } else {
                format!("SINPE Móvil · {name} · {phone}")
                    .trim_matches('·')
                    .trim()
                    .to_string()
            }
        }
        Payment::Cash => "Efectivo".to_string(),
    }
}

fn review_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let subtotal = cart_subtotal(s);
    let mut body = col()
        .key("review-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(10.0);

    let mut items = col().key("review-items").w_full().gap(6.0);
    for (idx, item) in s.cart.iter().enumerate() {
        let product = &catalog::PRODUCTS[item.product_idx];
        items = items.child(
            row().key(format!("review-item-{idx}"))
                .w_full()
                .gap(8.0)
                .justify_between()
                .child(
                    col().grow(1.0).min_w(0.0).gap(1.0)
                        .child(
                            text(format!("{} × {}", item.qty, product.name))
                                .font(theme::BODY)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(product.business)
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .truncate(),
                        ),
                )
                .child(
                    text(format_price(item.unit_price * item.qty as i64))
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                ),
        );
    }
    body = body.child(
        col().key("review-card").w_full().padding(14.0).gap(8.0).radius(14.0)
            .fill(t.control).border(1.0, t.panel_border).border_layout().child(items),
    );

    let fulfillment = match flow.fulfillment {
        Fulfillment::Pickup => "Recoger en el local".to_string(),
        Fulfillment::Delivery => {
            let addr = flow.address.text.trim();
            if addr.is_empty() {
                "Delivery express (sin dirección)".to_string()
            } else {
                format!("Delivery express · {addr}")
            }
        }
    };
    let shipping = if flow.fulfillment == Fulfillment::Pickup {
        "—".to_string()
    } else if DELIVERY_FEE == 0 {
        "Gratis".to_string()
    } else {
        format_price(DELIVERY_FEE)
    };
    body = body
        .child(summary_row("Entrega", &fulfillment, t))
        .child(summary_row("Pago", &payment_summary(flow), t))
        .child(
            col().key("review-totals")
                .w_full()
                .padding(14.0)
                .gap(6.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(summary_line("Subtotal", &format_price(subtotal), false, t))
                .child(summary_line("Envío", &shipping, false, t))
                .child(summary_line(
                    "Total",
                    &format_price(subtotal + if flow.fulfillment == Fulfillment::Delivery { DELIVERY_FEE } else { 0 }),
                    true,
                    t,
                )),
        );

    let footer = row()
        .key("review-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(secondary_button("Atrás", t).key("review-back").on_press(|state: &mut State| {
            if let Some(flow) = state.flow.as_mut() {
                flow.step = Step::Payment;
            }
        }))
        .child(primary_button("Confirmar pedido", t).key("order-confirm").on_press(
            |state: &mut State| {
                let Some(flow) = state.flow.as_mut() else { return };
                state.order_seq += 1;
                let subtotal = state.cart.iter().map(|i| i.unit_price * i.qty as i64).sum();
                let fee = if flow.fulfillment == Fulfillment::Delivery { DELIVERY_FEE } else { 0 };
                let address = flow.address.text.trim().to_string();
                let payment_note = payment_summary(flow);
                let order = PlacedOrder {
                    number: format!("LM-{:04}", state.order_seq),
                    items: state.cart.clone(),
                    fulfillment: flow.fulfillment,
                    payment: flow.payment,
                    address,
                    payment_note,
                    subtotal,
                    fee,
                    total: subtotal + fee,
                };
                state.orders.insert(0, order.clone());
                state.cart.clear();
                flow.order = Some(order);
                flow.step = Step::Done;
                state.active_order = Some(crate::ActiveOrder);
            },
        ));
    (body, footer)
}

fn summary_row(label: &str, value: &str, t: &Tokens) -> El {
    col()
        .key(format!("summary-{label}"))
        .w_full()
        .padding(12.0)
        .gap(2.0)
        .radius(12.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CAPTION).color(t.text_secondary))
        .child(text(value.to_string()).font(theme::BODY).color(t.text).wrap())
}

fn summary_line(label: &str, value: &str, strong: bool, t: &Tokens) -> El {
    row()
        .w_full()
        .justify_between()
        .center_y()
        .child(
            text(label.to_string())
                .font(if strong { theme::CARD_TITLE } else { theme::BODY })
                .color(if strong { t.text } else { t.text_secondary }),
        )
        .child(
            text(value.to_string())
                .font(if strong { theme::PRICE_LG } else { theme::PRICE })
                .color(t.text),
        )
}

fn done_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let Some(order) = flow.order.as_ref() else {
        return (
            col().key("done-missing").grow(1.0).w_full().center().child(
                text("No hay pedido").font(theme::BODY).color(t.text_secondary),
            ),
            row().key("done-footer-empty").w_full().px(18.0).py(14.0),
        );
    };
    let items_count: u32 = order.items.iter().map(|i| i.qty).sum();
    let items_label = match items_count {
        1 => "1 artículo".to_string(),
        n => format!("{n} artículos"),
    };
    let mut body = col()
        .key("done-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .center()
        .gap(10.0)
        .child(
            el().key("done-check")
                .size(56.0, 56.0)
                .radius(28.0)
                .fill(t.text)
                .center()
                .child(icon(&CHECK_ICON, 26.0).color(t.canvas)),
        )
        .child(
            text("¡Pedido confirmado!")
                .font(theme::PRODUCT_TITLE)
                .color(t.text)
                .align(Align::Center),
        )
        .child(
            text(format!("Número {} · {}", order.number, items_label))
                .font(theme::BODY)
                .color(t.text_secondary)
                .align(Align::Center),
        )
        .child(summary_row("Entrega", &match order.fulfillment {
            Fulfillment::Pickup => "Recoger en el local".to_string(),
            Fulfillment::Delivery => format!("Delivery express · {}", order.address),
        }, t))
        .child(summary_row("Pago", &order.payment_note, t))
        .child(summary_row("Total", &format_price(order.total), t));

    if order.fulfillment == Fulfillment::Delivery {
        body = body.child(location::map_panel(s, t, true));
    }

    body = body.child(
        text("Te avisaremos cuando el negocio acepte el pedido.")
            .key("done-caption")
            .font(theme::CAPTION)
            .color(t.text_secondary)
            .align(Align::Center)
            .wrap(),
    );

    let footer = row()
        .key("done-footer")
        .w_full()
        .px(18.0)
        .py(14.0)
        .justify_end()
        .child(primary_button("Volver al inicio", t).key("done-close").on_press(
            |state: &mut State| {
                state.flow = None;
            },
        ));
    (body, footer)
}

fn order_timeline(number: &str, t: &Tokens) -> El {
    const STAGES: [&str; 4] = ["Confirmado", "Preparando", "En camino", "Entregado"];
    let mut steps = row()
        .key(format!("order-timeline-{number}"))
        .w_full()
        .gap(6.0);
    for (idx, label) in STAGES.iter().enumerate() {
        let current = idx == 0;
        steps = steps.child(
            col()
                .key(format!("order-timeline-step-{number}-{idx}"))
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    el().key(format!("order-timeline-bar-{number}-{idx}"))
                        .w_full()
                        .h(6.0)
                        .radius(3.0)
                        .fill(if current { t.accent } else { t.control_strong }),
                )
                .child(
                    text(*label)
                        .font(theme::CHIP_SUB)
                        .color(if current { t.text } else { t.text_secondary })
                        .truncate(),
                ),
        );
    }
    col()
        .key(format!("order-status-{number}"))
        .w_full()
        .gap(4.0)
        .child(steps)
        .child(
            text("Estado actual: Confirmado")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        )
}

/// Pedidos section for the Cliente role: orders placed in this session.
pub fn orders_panel(s: &State, t: &Tokens) -> El {
    let mut list = col()
        .key("orders-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(10.0);
    list = list.child(
        row().key("orders-head").w_full().center_y().justify_between().child(
            text("Tus pedidos").font(theme::SECTION_TITLE).color(t.text),
        ).child(
            text(match s.orders.len() {
                1 => "1 pedido".to_string(),
                n => format!("{n} pedidos"),
            })
            .font(theme::CAPTION)
            .color(t.text_secondary),
        ),
    );
    if s.orders.is_empty() {
        list = list.child(
            col().key("orders-empty").w_full().py(24.0).center().gap(6.0)
                .child(text("Sin pedidos todavía").font(theme::PANEL_TITLE).color(t.text))
                .child(
                    text("Cuando confirmes un pedido aparecerá aquí.")
                        .font(theme::BODY)
                        .color(t.text_secondary),
                ),
        );
    } else {
        for order in &s.orders {
            let count: u32 = order.items.iter().map(|i| i.qty).sum();
            let mut names = col().key("order-names").gap(2.0);
            for item in order.items.iter().take(3) {
                let product = &catalog::PRODUCTS[item.product_idx];
                names = names.child(
                    text(format!("{} × {}", item.qty, product.name))
                        .font(theme::BODY)
                        .color(t.text)
                        .truncate(),
                );
            }
            if order.items.len() > 3 {
                names = names.child(
                    text(format!("+{} más", order.items.len() - 3))
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                );
            }
            let reorder_items = order.items.clone();
            let reorder = interactive(
                row().key(format!("reorder-{}", order.number))
                    .role("button")
                    .label("Volver a pedir")
                    .focusable(true)
                    .h(30.0)
                    .px(12.0)
                    .gap(6.0)
                    .radius(15.0)
                    .center_y()
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .hover_fill(t.control_strong)
                    .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                        state.cart.extend(reorder_items.iter().cloned());
                        state.flow = Some(Flow::default());
                        toasts::push(
                            state,
                            tx,
                            "Pedido agregado al carrito",
                            toasts::ToastKind::Success,
                        );
                    })
                    .child(icon(&REPEAT_ICON, 13.0).color(t.text))
                    .child(text("Volver a pedir").font(theme::TAB_LABEL).color(t.text)),
            );
            list = list.child(
                col().key(format!("order-{}", order.number))
                    .w_full()
                    .padding(14.0)
                    .gap(8.0)
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        row().w_full().center_y().justify_between()
                            .child(text(order.number.clone()).font(theme::CARD_TITLE).color(t.text))
                            .child(
                                row().h(20.0).px(8.0).radius(10.0).center_y()
                                    .fill(t.control_strong)
                                    .border(1.0, t.panel_border).border_layout()
                                    .child(text("Confirmado").font(theme::CHIP_SUB).color(t.text)),
                            ),
                    )
                    .child(order_timeline(&order.number, t))
                    .child(names)
                    .child(
                        row().w_full().center_y().justify_between()
                            .child(
                                text(format!("{} · {} · {count} art.", order.fulfillment.label(), order.payment.label()))
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .truncate(),
                            )
                            .child(text(format_price(order.total)).font(theme::PRICE).color(t.text)),
                    )
                    .child(
                        row().key(format!("order-actions-{}", order.number))
                            .w_full()
                            .center_y()
                            .justify_end()
                            .child(reorder),
                    ),
            );
        }
    }
    panel_shell("panel-left", t).child(list)
}
