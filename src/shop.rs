//! Commerce flow — product virtual window, cart, checkout and orders.
//!
//! Flow: view product → select options → add to cart → choose pickup or
//! express delivery (OpenStreetMap) → choose payment (SINPE Móvil, cash;
//! card shown but disabled) → confirm → see the order.
//!
//! Layers are tonal only (dialog → tonal card → field), zero drop shadows.
//! Controls use SNAPPY motion with fast press feedback and never scale whole
//! rows. Modals dismiss only on outside click, close button, or Escape.

use rune::{
    Align, Autofill, Beat, Color, Easing, El, Icon, InputMode, ScrollSpec, Sequence, SurfaceFit,
    TextEdit, TextStyle, col, el, icon, row, text, text_input,
};

use crate::State;
use crate::catalog::{self, Business, OptionGroup, Product};
use crate::home::format_price;
use crate::icons::{
    ARROW_RIGHT_ICON, COPY_ICON, BAG_ICON, BANKNOTE_ICON, CHECK_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON,
    CLOCK_ICON, CREDIT_CARD_ICON, HEART_ICON, MAP_PIN_ICON, MINUS_ICON, PLUS_ICON, REPEAT_ICON,
    STORE_ICON, TRUCK_ICON, WALLET_ICON, X_ICON,
};
use crate::location;
use crate::theme::{self, Tokens};
use crate::toasts;
use crate::view::{interactive, panel_shell};

/// Offline local quote. The mobile/API checkout uses the business's real
/// delivery fee or road quote; desktop local orders charge a flat delivery.
const DELIVERY_FEE: i64 = 1_500;
/// Fixed platform service fee per order (IVA included), matching LUMON terms.
pub const SERVICE_FEE: i64 = 150;

/// One-shot confirmation beats: the outer success ring expands and fades once,
/// while the check circle pops in. Both hold their calm end pose.
const DONE_PULSE: &[Beat] = &[
    Beat::new(0.0).opacity(0.65).scale(0.78),
    Beat::new(0.9)
        .opacity(0.0)
        .scale(1.28)
        .easing(Easing::EASE_OUT),
];
const DONE_POP: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).scale(0.84),
    Beat::new(0.34)
        .opacity(1.0)
        .scale(1.0)
        .easing(Easing::EASE_OUT),
];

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
        let product = &catalog::products()[idx];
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
                if self
                    .selection
                    .get(gi)
                    .and_then(|s| s.get(ci))
                    .copied()
                    .unwrap_or(false)
                {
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
                if self
                    .selection
                    .get(gi)
                    .and_then(|s| s.get(ci))
                    .copied()
                    .unwrap_or(false)
                {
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
    /// Delivery fee (0 for pickup).
    pub fee: i64,
    /// Fixed LUMON platform service fee.
    pub service_fee: i64,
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

fn business_index(name: &str) -> Option<usize> {
    catalog::businesses().iter().position(|b| b.name == name)
}

/// Unique businesses in an order, sorted for a stable list.
fn order_business_names(items: &[CartItem]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = items
        .iter()
        .filter_map(|i| catalog::products().get(i.product_idx).map(|p| p.business))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn fulfillment_icon(fulfillment: Fulfillment) -> &'static Icon {
    match fulfillment {
        Fulfillment::Pickup => &STORE_ICON,
        Fulfillment::Delivery => &TRUCK_ICON,
    }
}

fn payment_icon(payment: Payment) -> &'static Icon {
    match payment {
        Payment::Sinpe => &WALLET_ICON,
        Payment::Cash => &BANKNOTE_ICON,
    }
}

fn fulfillment_text(fulfillment: Fulfillment, address: &str, items: &[CartItem]) -> String {
    match fulfillment {
        Fulfillment::Pickup => {
            let names = order_business_names(items);
            if names.is_empty() {
                "Recoger en el local".to_string()
            } else {
                format!("Recoger en el local · {}", names.join(", "))
            }
        }
        Fulfillment::Delivery => {
            let addr = address.trim();
            if addr.is_empty() {
                "Delivery express (sin dirección)".to_string()
            } else {
                format!("Delivery express · {addr}")
            }
        }
    }
}

/// Shop control wrapper: shared SNAPPY motion, Return activation and the
/// LUMON accent focus ring.
fn control(e: El, t: &Tokens) -> El {
    interactive(e)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.accent)
}

/// Titlebar capsule: opens the cart/checkout flow.
pub fn cart_button(s: &State, t: &Tokens) -> El {
    let count = cart_count(s);
    let label = match count {
        1 => "Carrito, 1 artículo".to_string(),
        n => format!("Carrito, {n} artículos"),
    };
    let mut button = control(
        row()
            .key("cart-button")
            .role("button")
            .label(label)
            .help("Ver carrito")
            .focusable(true)
            .no_window_drag()
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .radius(10.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                state.flow = Some(Flow::default());
                let ring = tx.focus_visible();
                tx.focus_when_shown(if count > 0 { "cart-next" } else { "cart-close" }, ring);
            })
            .child(icon(&BAG_ICON, 15.0).color(t.text))
            .child(text("Carrito").font(theme::TAB_LABEL).color(t.text)),
        t,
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
    control(
        el().key(key)
            .role("button")
            .label("Cerrar")
            .help("Cerrar")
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
        t,
    )
}

fn primary_button(label: &str, t: &Tokens) -> El {
    control(
        row()
            .role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(20.0)
            .radius(22.0)
            .center_y()
            .fill(t.accent)
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .child(
                text(label.to_string())
                    .font(theme::BUTTON)
                    .color(t.on_accent),
            ),
        t,
    )
}

fn primary_button_with(label: &str, ic: &'static Icon, after: bool, t: &Tokens) -> El {
    let mut button = row()
        .role("button")
        .label(label)
        .focusable(true)
        .h(44.0)
        .px(20.0)
        .gap(8.0)
        .radius(22.0)
        .center_y()
        .fill(t.accent)
        .hover_fill(t.accent_hover)
        .press_fill(t.accent_press);
    if after {
        button = button
            .child(
                text(label.to_string())
                    .font(theme::BUTTON)
                    .color(t.on_accent),
            )
            .child(icon(ic, 16.0).color(t.on_accent));
    } else {
        button = button.child(icon(ic, 16.0).color(t.on_accent)).child(
            text(label.to_string())
                .font(theme::BUTTON)
                .color(t.on_accent),
        );
    }
    control(button, t)
}

fn secondary_button(label: &str, t: &Tokens) -> El {
    control(
        row()
            .role("button")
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
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .child(text(label.to_string()).font(theme::BUTTON).color(t.text)),
        t,
    )
}

fn secondary_button_with(label: &str, ic: &'static Icon, t: &Tokens) -> El {
    control(
        row()
            .role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(16.0)
            .gap(6.0)
            .radius(22.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .child(icon(ic, 15.0).color(t.text))
            .child(text(label.to_string()).font(theme::BUTTON).color(t.text)),
        t,
    )
}

/// Compact quantity stepper used in the product window and cart rows.
/// The track sits on `panel` so it reads as a well inside a tonal card.
fn stepper(
    key: String,
    qty: u32,
    t: &Tokens,
    on_minus: impl Fn(&mut State) + 'static,
    on_plus: impl Fn(&mut State) + 'static,
) -> El {
    let at_min = qty <= 1;
    let at_max = qty >= 99;
    let mut minus = el()
        .key(format!("{key}-minus"))
        .role("button")
        .label("Quitar uno")
        .help(if at_min {
            "Cantidad mínima: 1"
        } else {
            "Quitar uno"
        })
        .focusable(!at_min)
        .size(26.0, 26.0)
        .radius(13.0)
        .center()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout();
    if at_min {
        minus = minus.disabled(true);
    } else {
        minus = minus
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .on_press(on_minus);
    }
    let minus = control(
        minus.child(icon(&MINUS_ICON, 13.0).color(if at_min { t.text_secondary } else { t.text })),
        t,
    );
    let mut plus = el()
        .key(format!("{key}-plus"))
        .role("button")
        .label("Agregar uno")
        .help(if at_max {
            "Cantidad máxima: 99"
        } else {
            "Agregar uno"
        })
        .focusable(!at_max)
        .size(26.0, 26.0)
        .radius(13.0)
        .center()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout();
    if at_max {
        plus = plus.disabled(true);
    } else {
        plus = plus
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .on_press(on_plus);
    }
    let plus = control(
        plus.child(icon(&PLUS_ICON, 13.0).color(if at_max { t.text_secondary } else { t.text })),
        t,
    );
    row()
        .key(key)
        .h(32.0)
        .px(3.0)
        .gap(6.0)
        .radius(16.0)
        .center_y()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(minus)
        .child(
            text(format!("{qty}"))
                .font(theme::CARD_TITLE)
                .color(t.text)
                .min_w(20.0)
                .align(Align::Center),
        )
        .child(plus)
}

/// Option pill inside a tonal group card: rests on `panel`, accent when picked.
fn option_pill(
    key: String,
    label: String,
    selected: bool,
    disabled: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if selected {
        t.on_accent
    } else if disabled {
        t.text_secondary
    } else {
        t.text
    };
    let mut pill = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .checked(selected)
        .focusable(!disabled)
        .h(32.0)
        .px(12.0)
        .radius(16.0)
        .center_y()
        .fill(if selected { t.accent } else { t.panel })
        .border(1.0, if selected { t.accent } else { t.panel_border })
        .border_layout();
    if disabled {
        pill = pill.disabled(true);
    } else {
        pill = pill
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_press
            } else {
                t.control_strong
            })
            .on_press(on_press);
    }
    control(pill.child(text(label).font(theme::TAB_LABEL).color(fg)), t)
}

/// Large selector pill (fulfilment and payment) with a leading icon.
fn big_pill(
    key: String,
    label: String,
    ic: &'static Icon,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if selected { t.on_accent } else { t.text };
    control(
        row()
            .key(key)
            .role("button")
            .label(label.clone())
            .checked(selected)
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(44.0)
            .px(14.0)
            .gap(8.0)
            .radius(22.0)
            .center_y()
            .justify_center()
            .fill(if selected { t.accent } else { t.control })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_press
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(icon(ic, 16.0).color(fg))
            .child(text(label).font(theme::TAB_LABEL).color(fg).truncate()),
        t,
    )
}

fn section_label(label: &str, t: &Tokens) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text(label.to_uppercase())
                .font(theme::EYEBROW)
                .color(t.text_secondary),
        )
        .child(el().grow(1.0).h(1.0).fill(t.panel_border))
}

/// Virtual window showing a product: photo pane with business caption,
/// header pills, tonal option groups, quantity card and total footer.
pub fn product_modal(s: &State, t: &Tokens) -> El {
    let Some(view) = s.product_view.as_ref() else {
        return el().key("product-modal-none");
    };
    let product = &catalog::products()[view.idx];
    let photo = s.photos.as_ref().and_then(|p| p.product(view.idx));
    let unit = view.unit_price(product);
    let valid = view.valid(product);
    let missing_group = product
        .options
        .iter()
        .enumerate()
        .find(|(gi, group)| {
            group.required
                && !view
                    .selection
                    .get(*gi)
                    .is_some_and(|s| s.iter().any(|on| *on))
        })
        .map(|(_, group)| group.name);
    let business: Option<&Business> =
        business_index(product.business).map(|i| &catalog::businesses()[i]);
    let city = business.map(|b| b.city).unwrap_or("Limón");
    let prep = business.map(|b| b.prep_minutes).unwrap_or(25);
    let options_count: usize = product.options.iter().map(|g| g.choices.len()).sum();

    // Header pills: category + preparation time (+ option count if any).
    let mut header_pills = row()
        .key("product-pills")
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .child(
            row()
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .center_y()
                .fill(t.accent_soft)
                .child(
                    text(product.category.to_string())
                        .font(theme::CHIP_SUB)
                        .color(t.accent_text),
                ),
        )
        .child(
            row()
                .h(22.0)
                .px(8.0)
                .gap(4.0)
                .radius(11.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(icon(&CLOCK_ICON, 11.0).color(t.text_secondary))
                .child(
                    text(format!("{prep} min"))
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    if options_count > 0 {
        header_pills = header_pills.child(
            row()
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(match options_count {
                        1 => "1 opción".to_string(),
                        n => format!("{n} opciones"),
                    })
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
                ),
        );
    }

    let mut info = col()
        .key("product-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        .gap(14.0)
        .child(
            text(product.name)
                .key("product-name")
                .font(theme::PRODUCT_TITLE)
                .color(t.text)
                .wrap(),
        );
    if !product.description.is_empty() {
        info = info.child(
            col()
                .key("product-desc-card")
                .w_full()
                .child(
                    text(product.description)
                        .key("product-description")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    }

    for (gi, group) in product.options.iter().enumerate() {
        let mut header = row()
            .key(format!("og-head-{gi}"))
            .gap(8.0)
            .center_y()
            .child(text(group.name).font(theme::CARD_TITLE).color(t.text));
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
        let mut choices = row().key(format!("og-{gi}")).w_full().flex_wrap().gap(6.0);
        for (ci, choice) in group.choices.iter().enumerate() {
            let selected = view
                .selection
                .get(gi)
                .and_then(|s| s.get(ci))
                .copied()
                .unwrap_or(false);
            let at_cap = group.multi
                && !selected
                && view
                    .selection
                    .get(gi)
                    .is_some_and(|s| s.iter().filter(|on| **on).count() >= group.max.max(1));
            let label = if choice.delta > 0 {
                format!("{} +{}", choice.name, format_price(choice.delta))
            } else {
                choice.name.to_string()
            };
            let mut pill = option_pill(
                format!("opt-{gi}-{ci}"),
                label,
                selected,
                at_cap,
                t,
                move |state: &mut State| {
                    let Some(view) = state.product_view.as_mut() else {
                        return;
                    };
                    let groups = &catalog::products()[view.idx].options;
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
            );
            if at_cap {
                pill = pill.help(format!("Hasta {} opciones", group.max.max(1)));
            }
            choices = choices.child(pill);
        }
        info = info.child(
            col()
                .key(format!("og-wrap-{gi}"))
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(header)
                .child(choices),
        );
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
        row()
            .key("pv-qty-row")
            .w_full()
            .padding(12.0)
            .gap(12.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .center_y()
            .justify_between()
            .child(
                col()
                    .gap(1.0)
                    .child(text("Cantidad").font(theme::CARD_TITLE).color(t.text))
                    .child(
                        text(format!("{} c/u", format_price(unit)))
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            )
            .child(qty),
    );

    let total = unit * view.qty as i64;
    let options_delta: i64 = view
        .choices(product)
        .iter()
        .map(|(_, delta)| *delta)
        .filter(|delta| *delta > 0)
        .sum();
    let mut total_col = col()
        .key("product-total-col")
        .gap(1.0)
        .child(text("Total").font(theme::CAPTION).color(t.text_secondary))
        .child(
            text(format_price(total))
                .key("product-total")
                .font(theme::PRICE_LG)
                .color(t.text),
        );
    if options_delta > 0 {
        total_col = total_col
            .child(
                text(format!("{} × {}", view.qty, format_price(product.price)))
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            )
            .child(
                text(format!(
                    "Opciones +{}",
                    format_price(options_delta * view.qty as i64)
                ))
                .key("options-delta")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
            );
    } else {
        total_col = total_col.child(
            text(format!("{} × {}", view.qty, format_price(product.price)))
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );
    }
    let footer = row()
        .key("product-footer")
        .w_full()
        .px(20.0)
        .pt(12.0)
        .pb(18.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], t.panel_border)
        .child(total_col);
    let footer = if valid {
        footer.child(
            primary_button_with("Agregar al carrito", &BAG_ICON, false, t)
                .key("add-to-cart")
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(view) = state.product_view.take() {
                        let product = &catalog::products()[view.idx];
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
                }),
        )
    } else {
        let missing = missing_group.unwrap_or("este producto");
        footer.child(
            row()
                .key("add-to-cart-disabled")
                .role("button")
                .label(format!("Elige una opción en {missing} para continuar"))
                .help(format!("Falta elegir en {missing}"))
                .disabled(true)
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
        "Guardar en favoritos"
    };
    let fav = control(
        el().key("product-fav")
            .role("button")
            .label(fav_label)
            .help(fav_label)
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
                let Some(view) = state.product_view.as_ref() else {
                    return;
                };
                let idx = view.idx;
                if let Some(pos) = state.favorites.iter().position(|f| *f == idx) {
                    state.favorites.remove(pos);
                    toasts::push(state, tx, "Quitado de favoritos", toasts::ToastKind::Info);
                } else {
                    state.favorites.push(idx);
                    toasts::push(
                        state,
                        tx,
                        "Guardado en favoritos",
                        toasts::ToastKind::Success,
                    );
                    if let Some(product) = catalog::products().get(idx) {
                        crate::notifications::push(
                            state,
                            tx,
                            "Guardado en favoritos",
                            format!("{} · {}", product.name, product.business),
                            crate::notifications::NoticeKind::Favorite,
                        );
                    }
                }
            })
            .child(icon(&HEART_ICON, 15.0).color(if is_fav { t.danger } else { t.text_secondary })),
        t,
    );

    let close = close_button("product-close", t).on_press(|state: &mut State| {
        state.product_view = None;
    });

    let head = row()
        .key("product-head")
        .w_full()
        .min_h(64.0)
        .px(20.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.panel_border)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(5.0)
                .child(
                    text(format!("{} · {city}", product.business))
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                )
                .child(header_pills),
        )
        .child(row().gap(6.0).center_y().child(fav).child(close));

    let photo_caption = row()
        .key("product-photo-caption")
        .pin(Some(14.0), None, None, Some(14.0))
        .w(240.0)
        .padding(10.0)
        .gap(8.0)
        .radius(12.0)
        .center_y()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(icon(&STORE_ICON, 15.0).color(t.text_secondary))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(product.business.to_string())
                        .font(theme::CHIP_TITLE)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(city.to_string())
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        );

    let photo_pane = el()
        .key("product-photo")
        .w_frac(0.42)
        .h_full()
        .child(photo_el(photo, t))
        .child(photo_caption);

    let dialog = row()
        .key("product-dialog")
        .role("dialog")
        .label("Ventana de producto")
        .w(780.0)
        .h(540.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| state.product_view = None)
        .child(photo_pane)
        .child(
            col()
                .key("product-pane")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .child(head)
                .child(
                    col()
                        .key("product-scroll-wrap")
                        .grow(1.0)
                        .min_h(0.0)
                        .w_full()
                        .px(20.0)
                        .child(info),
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
        Step::Cart => ("", "Tu carrito"),
        Step::Fulfillment => ("", "Entrega"),
        Step::Payment => ("", "Pago"),
        Step::Review => ("", "Confirmar pedido"),
        Step::Done => ("", "Pedido confirmado"),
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
        .min_h(64.0)
        .px(20.0)
        .py(10.0)
        .center_y()
        .justify_between()
        .child({
            let mut head = col().gap(1.0);
            if !eyebrow.is_empty() {
                head = head.child(text(eyebrow).font(theme::EYEBROW).color(t.text_secondary));
            }
            head.child(text(title).font(theme::SECTION_TITLE).color(t.text))
        })
        .child(close_button("flow-close", t).on_press(|state: &mut State| {
            state.flow = None;
        }));

    let mut progress = row()
        .key("flow-progress")
        .w_full()
        .px(20.0)
        .pb(8.0)
        .gap(4.0);
    for i in 0..4 {
        progress = progress.child(
            el().key(format!("step-{i}"))
                .grow(1.0)
                .h(4.0)
                .radius(2.0)
                .fill(if i <= current {
                    t.accent
                } else {
                    t.control_strong
                }),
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
            col()
                .key("flow-body-wrap")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .px(20.0)
                .child(body),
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
            .child(
                el().size(64.0, 64.0)
                    .radius(32.0)
                    .fill(t.control)
                    .center()
                    .child(icon(&BAG_ICON, 28.0).color(t.text_secondary)),
            )
            .child(
                text("Carrito vacío")
                    .font(theme::PANEL_TITLE)
                    .color(t.text),
            )
            .child(
                text("Agrega productos para comenzar.")
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .align(Align::Center),
            )
    } else {
        let mut list = col()
            .key("cart-list")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(16.0)
            .scroll_margin(16.0)
            .gap(10.0)
            .pb(6.0);
        for (idx, item) in s.cart.iter().enumerate() {
            let product = &catalog::products()[item.product_idx];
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
                    text(format!(
                        "{} · {} c/u",
                        product.business,
                        format_price(item.unit_price)
                    ))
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
            let remove = control(
                row()
                    .key(format!("cart-remove-{idx}"))
                    .role("button")
                    .label(format!("Quitar {}", product.name))
                    .focusable(true)
                    .h(26.0)
                    .px(9.0)
                    .radius(13.0)
                    .center_y()
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .hover_fill(t.control_strong)
                    .press(t.press)
                    .press_fill(t.control_strong)
                    .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                        if idx < state.cart.len() {
                            state.cart.remove(idx);
                            toasts::push(state, tx, "Producto quitado", toasts::ToastKind::Info);
                        }
                        if state.cart.is_empty() {
                            let ring = tx.focus_visible();
                            tx.focus_when_shown("cart-close", ring);
                        }
                    })
                    .child(text("Quitar").font(theme::CHIP_SUB).color(t.text_secondary)),
                t,
            );
            let line_total = item.unit_price * item.qty as i64;
            list = list.child(
                row()
                    .key(format!("cart-item-{idx}"))
                    .w_full()
                    .padding(10.0)
                    .gap(12.0)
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
                        col()
                            .key("cart-item-actions")
                            .gap(6.0)
                            .items_end()
                            .child(
                                text(format_price(line_total))
                                    .font(theme::PRICE)
                                    .color(t.text),
                            )
                            .child(stepper)
                            .child(remove),
                    ),
            );
        }
        list
    };

    let subtotal = cart_subtotal(s);
    let count = cart_count(s);
    let summary = row()
        .key("cart-summary")
        .w_full()
        .padding(14.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .gap(1.0)
                .child(
                    text(if count == 0 {
                        "Subtotal".to_string()
                    } else {
                        format!("Subtotal · {count} art.")
                    })
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
                )
                .child(
                    text(format_price(subtotal))
                        .font(theme::PRICE_LG)
                        .color(t.text),
                ),
        );
    let summary = if s.cart.is_empty() {
        summary.child(
            secondary_button("Cerrar", t)
                .key("cart-close")
                .default_button()
                .autofocus()
                .on_press(|state: &mut State| {
                    state.flow = None;
                }),
        )
    } else {
        summary.child(
            row().center_y().gap(8.0)
                .child(
                    interactive(
                        row().key("cart-clear")
                            .role("button")
                            .label("Vaciar carrito")
                            .focusable(true)
                            .press_on_return()
                            .focus_ring(2.0, 2.0, t.accent)
                            .h(36.0)
                            .px(12.0)
                            .radius(18.0)
                            .center_y()
                            .fill(t.panel)
                            .border(1.0, t.panel_border)
                            .border_layout()
                            .hover(t.hover)
                            .hover_fill(t.control_strong)
                            .press(t.press)
                            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                                state.cart.clear();
                                toasts::push(
                                    state,
                                    tx,
                                    "Carrito vaciado",
                                    toasts::ToastKind::Info,
                                );
                            })
                            .child(
                                text("Vaciar")
                                    .font(theme::TAB_LABEL)
                                    .color(t.text_secondary),
                            ),
                    ),
                )
                .child(
                    primary_button_with("Continuar", &ARROW_RIGHT_ICON, true, t)
                        .key("cart-next")
                .default_button()
                .autofocus()
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(flow) = state.flow.as_mut() {
                        flow.step = Step::Fulfillment;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("ful-next", ring);
                }),
                ),
        )
    };
    let footer = row()
        .key("cart-footer")
        .w_full()
        .px(20.0)
        .pt(10.0)
        .pb(20.0)
        .child(summary);
    (body, footer)
}

/// Optional keyboard and autofill hints for a checkout field.
#[derive(Default)]
struct FieldTweak {
    input_mode: Option<InputMode>,
    autofill: Option<Autofill>,
}

/// Field caption shared by the delivery and SINPE steps.
fn field_label(label: &str, t: &Tokens) -> El {
    text(label).font(theme::CARD_TITLE).color(t.text)
}

fn field_capsule(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    t: &Tokens,
    edit: &TextEdit,
    bg: Color,
    leading: Option<&'static Icon>,
    bind: fn(&mut State) -> Option<&mut TextEdit>,
    tweak: FieldTweak,
) -> El {
    let mut field = row()
        .key(key)
        .w_full()
        .h(46.0)
        .radius(23.0)
        .fill(bg)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.accent)
        .px(15.0)
        .gap(8.0)
        .center_y();
    if let Some(ic) = leading {
        field = field.child(icon(ic, 15.0).color(t.text_secondary));
    }
    let mut input = text_input(edit, theme::BODY)
        .key("input")
        .label(label)
        .placeholder(placeholder, t.text_secondary)
        .color(t.text)
        .align_y(Align::Center)
        .grow(1.0)
        .shrink()
        .h(38.0)
        .single_line()
        .on_edit_opt(bind);
    if let Some(mode) = tweak.input_mode {
        input = input.input_mode(mode);
    }
    if let Some(hint) = tweak.autofill {
        input = input.autofill(hint);
    }
    field.child(input)
}

fn fulfillment_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let pickup_active = flow.fulfillment == Fulfillment::Pickup;
    let delivery_active = flow.fulfillment == Fulfillment::Delivery;
    let segmented = row()
        .key("fulfillment-pills")
        .w_full()
        .gap(10.0)
        .child(big_pill(
            "ful-pickup".to_string(),
            Fulfillment::Pickup.label().to_string(),
            &STORE_ICON,
            pickup_active,
            t,
            |state: &mut State| {
                if let Some(flow) = state.flow.as_mut() {
                    flow.fulfillment = Fulfillment::Pickup;
                }
            },
        ))
        .child(big_pill(
            "ful-delivery".to_string(),
            Fulfillment::Delivery.label().to_string(),
            &TRUCK_ICON,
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
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        .gap(12.0)
        .pb(6.0)
        .child(segmented);

    if delivery_active {
        body = body
            .child(field_label("Dirección de entrega", t))
            .child(field_capsule(
                "address-field",
                "Dirección de entrega",
                "Provincia, cantón, señas…",
                t,
                &flow.address,
                t.control,
                Some(&MAP_PIN_ICON),
                |state| state.flow.as_mut().map(|f| &mut f.address),
                FieldTweak::default(),
            ))
            .child(
                text("Ubicación de entrega")
                    .font(theme::CARD_TITLE)
                    .color(t.text),
            )
            .child(location::user_location_row(s, t))
            .child(location::map_panel(s, t, true))
            .child(
                text("El negocio confirma el tiempo de entrega.")
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .wrap(),
            );
    } else {
        let names = order_business_names(&s.cart);
        let count_label = match names.len() {
            1 => "1 negocio".to_string(),
            n => format!("{n} negocios"),
        };
        let mut cards = col().key("pickup-card").w_full().gap(8.0);
        if names.is_empty() {
            cards = cards.child(
                col()
                    .w_full()
                    .padding(14.0)
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text("Agrega productos al carrito para ver dónde recogerlos.")
                            .font(theme::BODY)
                            .color(t.text_secondary)
                            .wrap(),
                    ),
            );
        }
        for (slot, name) in names.iter().enumerate() {
            if let Some(biz_idx) = business_index(name) {
                let biz = &catalog::businesses()[biz_idx];
                let photo = s.photos.as_ref().and_then(|p| p.business(biz_idx));
                cards = cards.child(
                    row()
                        .key(format!("pickup-biz-{biz_idx}"))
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
                                .size(46.0, 46.0)
                                .radius(10.0)
                                .clip_rounded(10.0)
                                .fill(t.control_strong)
                                .child(photo_el(photo, t)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(biz.name)
                                        .font(theme::CARD_TITLE)
                                        .color(t.text)
                                        .truncate(),
                                )
                                .child(
                                    text(biz.address)
                                        .font(theme::CAPTION)
                                        .color(t.text_secondary)
                                        .wrap(),
                                )
                                .child(
                                    row()
                                        .gap(4.0)
                                        .center_y()
                                        .child(icon(&CLOCK_ICON, 11.0).color(t.text_secondary))
                                        .child(
                                            text(format!(
                                                "{} · {} min",
                                                biz.category, biz.prep_minutes
                                            ))
                                            .font(theme::CHIP_SUB)
                                            .color(t.text_secondary)
                                            .truncate(),
                                        ),
                                ),
                        ),
                );
            } else {
                cards = cards.child(
                    row()
                        .key(format!("pickup-biz-fallback-{slot}"))
                        .w_full()
                        .padding(10.0)
                        .gap(10.0)
                        .radius(14.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .center_y()
                        .child(icon(&STORE_ICON, 16.0).color(t.text_secondary))
                        .child(
                            text((*name).to_string())
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        ),
                );
            }
        }
        body = body
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        text("Recogerás tu pedido en")
                            .font(theme::CARD_TITLE)
                            .color(t.text),
                    )
                    .child(
                        text(count_label)
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            )
            .child(cards)
            .child(
                text("El negocio confirma el horario de retiro.")
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .wrap(),
            );
    }

    let footer = row()
        .key("fulfillment-footer")
        .w_full()
        .px(20.0)
        .pt(10.0)
        .pb(20.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            secondary_button_with("Atrás", &CHEVRON_LEFT_ICON, t)
                .key("ful-back")
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(flow) = state.flow.as_mut() {
                        flow.step = Step::Cart;
                    }
                    let target = if state.cart.is_empty() {
                        "cart-close"
                    } else {
                        "cart-next"
                    };
                    let ring = tx.focus_visible();
                    tx.focus_when_shown(target, ring);
                }),
        )
        .child(
            primary_button_with("Continuar", &ARROW_RIGHT_ICON, true, t)
                .key("ful-next")
                .default_button()
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(flow) = state.flow.as_mut() {
                        flow.step = Step::Payment;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("pay-next", ring);
                }),
        );
    (body, footer)
}

fn payment_step(_s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let sinpe_active = flow.payment == Payment::Sinpe;
    let cash_active = flow.payment == Payment::Cash;

    let card_disabled = row()
        .key("pay-card-disabled")
        .role("button")
        .label("Tarjeta, próximamente")
        .disabled(true)
        .grow(1.0)
        .h(44.0)
        .px(10.0)
        .gap(6.0)
        .radius(22.0)
        .center_y()
        .justify_center()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(icon(&CREDIT_CARD_ICON, 16.0).color(t.text_secondary))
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
                .child(
                    text("Próximamente")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );

    let mut body = col()
        .key("payment-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        .gap(12.0)
        .pb(6.0)
        .child(
            row()
                .key("payment-pills")
                .w_full()
                .gap(8.0)
                .child(big_pill(
                    "pay-sinpe".to_string(),
                    Payment::Sinpe.label().to_string(),
                    &WALLET_ICON,
                    sinpe_active,
                    t,
                    |state: &mut State| {
                        if let Some(flow) = state.flow.as_mut() {
                            flow.payment = Payment::Sinpe;
                        }
                    },
                ))
                .child(big_pill(
                    "pay-cash".to_string(),
                    Payment::Cash.label().to_string(),
                    &BANKNOTE_ICON,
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
        body = body.child(
            col().key("sinpe-card")
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    row().gap(6.0).center_y()
                        .child(icon(&WALLET_ICON, 15.0).color(t.text_secondary))
                        .child(
                            text("Datos para SINPE Móvil")
                                .font(theme::CARD_TITLE)
                                .color(t.text),
                        ),
                )
                .child(
                    col().w_full().gap(4.0)
                        .child(field_label("Nombre en SINPE", t))
                        .child(field_capsule(
                            "sinpe-name",
                            "Nombre en SINPE",
                            "Nombre de quien envía",
                            t,
                            &flow.sinpe_name,
                            t.panel,
                            None,
                            |state| state.flow.as_mut().map(|f| &mut f.sinpe_name),
                            FieldTweak {
                                autofill: Some(Autofill::Name),
                                ..FieldTweak::default()
                            },
                        )),
                )
                .child(
                    col().w_full().gap(4.0)
                        .child(field_label("Teléfono SINPE", t))
                        .child(field_capsule(
                            "sinpe-phone",
                            "Teléfono SINPE",
                            "8888 8888",
                            t,
                            &flow.sinpe_phone,
                            t.panel,
                            None,
                            |state| state.flow.as_mut().map(|f| &mut f.sinpe_phone),
                            FieldTweak {
                                input_mode: Some(InputMode::Tel),
                                ..FieldTweak::default()
                            },
                        )),
                )
                .child(
                    col().w_full().gap(4.0)
                        .child(field_label("Referencia o comprobante", t))
                        .child(field_capsule(
                            "sinpe-ref",
                            "Referencia o comprobante",
                            "Número de comprobante",
                            t,
                            &flow.sinpe_ref,
                            t.panel,
                            None,
                            |state| state.flow.as_mut().map(|f| &mut f.sinpe_ref),
                            FieldTweak::default(),
                        )),
                )
                .child(el().w_full().h(1.0).fill(t.panel_border))
                .child(
                    text("Al confirmar verás los datos SINPE del negocio.")
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    } else {
        body = body.child(
            row()
                .key("cash-note")
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .center_y()
                .child(icon(&BANKNOTE_ICON, 18.0).color(t.text_secondary))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text("Pago en efectivo")
                                .font(theme::CARD_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text("Pagas en efectivo al retirar o al recibir tu pedido.")
                                .font(theme::BODY)
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                ),
        );
    }

    let footer = row()
        .key("payment-footer")
        .w_full()
        .px(20.0)
        .pt(10.0)
        .pb(20.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            secondary_button_with("Atrás", &CHEVRON_LEFT_ICON, t)
                .key("pay-back")
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(flow) = state.flow.as_mut() {
                        flow.step = Step::Fulfillment;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("ful-next", ring);
                }),
        )
        .child(
            primary_button_with("Revisar pedido", &ARROW_RIGHT_ICON, true, t)
                .key("pay-next")
                .default_button()
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(flow) = state.flow.as_mut() {
                        flow.step = Step::Review;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("order-confirm", ring);
                }),
        );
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
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        .gap(10.0)
        .pb(6.0)
        .child(section_label("Artículos", t));

    let mut items = col().key("review-items").w_full().gap(10.0);
    for (idx, item) in s.cart.iter().enumerate() {
        if idx > 0 {
            items = items.child(el().w_full().h(1.0).fill(t.panel_border));
        }
        let product = &catalog::products()[item.product_idx];
        let choices = item
            .choices
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        let mut copy = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(format!("{} × {}", item.qty, product.name))
                    .font(theme::BODY)
                    .color(t.text)
                    .truncate(),
            )
            .child(
                text(product.business.to_string())
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary)
                    .truncate(),
            );
        if !choices.is_empty() {
            copy = copy.child(
                text(choices)
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary)
                    .truncate(),
            );
        }
        items = items.child(
            row()
                .key(format!("review-item-{idx}"))
                .w_full()
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(copy)
                .child(
                    text(format_price(item.unit_price * item.qty as i64))
                        .font(theme::PRICE)
                        .color(t.text),
                ),
        );
    }
    body = body.child(
        col()
            .key("review-card")
            .w_full()
            .padding(14.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .child(items),
    );

    let fulfillment = fulfillment_text(flow.fulfillment, &flow.address.text, &s.cart);
    let shipping = if flow.fulfillment == Fulfillment::Pickup {
        "—".to_string()
    } else {
        format_price(DELIVERY_FEE)
    };
    let fee = if flow.fulfillment == Fulfillment::Delivery {
        DELIVERY_FEE
    } else {
        0
    };
    let total = subtotal + fee + SERVICE_FEE;

    body = body
        .child(section_label("Entrega", t))
        .child(summary_card(
            "Entrega",
            &fulfillment,
            fulfillment_icon(flow.fulfillment),
            theme::BODY,
            t,
        ))
        .child(section_label("Pago", t))
        .child(summary_card(
            "Pago",
            &payment_summary(flow),
            payment_icon(flow.payment),
            theme::BODY,
            t,
        ))
        .child(section_label("Totales", t))
        .child(
            col()
                .key("review-totals")
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(summary_line("Subtotal", &format_price(subtotal), false, t))
                .child(summary_line("Envío", &shipping, false, t))
                .child(summary_line(
                    "Servicio de plataforma",
                    &format_price(SERVICE_FEE),
                    false,
                    t,
                ))
                .child(el().w_full().h(1.0).fill(t.panel_border))
                .child(summary_line("Total", &format_price(total), true, t)),
        );

    let footer = row()
        .key("review-footer")
        .w_full()
        .px(20.0)
        .pt(10.0)
        .pb(20.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            secondary_button_with("Atrás", &CHEVRON_LEFT_ICON, t)
                .key("review-back")
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    if let Some(flow) = state.flow.as_mut() {
                        flow.step = Step::Payment;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("pay-next", ring);
                }),
        )
        .child(
            primary_button_with("Confirmar pedido", &CHECK_ICON, false, t)
                .key("order-confirm")
                .default_button()
                .on_press(|state: &mut State, tx: &mut rune::Tx| {
                    let Some(flow) = state.flow.as_ref() else {
                        return;
                    };
                    let fulfillment = flow.fulfillment;
                    let payment = flow.payment;
                    let address = flow.address.text.trim().to_string();
                    let payment_note = payment_summary(flow);
                    state.order_seq += 1;
                    let number = format!("LM-{:04}", state.order_seq);
                    let subtotal = cart_subtotal(state);
                    let fee = if fulfillment == Fulfillment::Delivery {
                        DELIVERY_FEE
                    } else {
                        0
                    };
                    let service_fee = SERVICE_FEE;
                    let order = PlacedOrder {
                        number,
                        items: state.cart.clone(),
                        fulfillment,
                        payment,
                        address,
                        payment_note,
                        subtotal,
                        fee,
                        service_fee,
                        total: subtotal + fee + service_fee,
                    };
                    state.orders.insert(0, order.clone());
                    state.cart.clear();
                    crate::notifications::push(
                        state,
                        tx,
                        "Pedido confirmado",
                        format!("{} · {}", order.number, format_price(order.total)),
                        crate::notifications::NoticeKind::Order,
                    );
                    state.active_order = Some(crate::ActiveOrder);
                    state.chat_collapsed = false;
                    if let Some(flow) = state.flow.as_mut() {
                        flow.order = Some(order);
                        flow.step = Step::Done;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("done-close", ring);
                }),
        );
    (body, footer)
}

fn summary_card(
    label: &str,
    value: &str,
    ic: &'static Icon,
    value_font: TextStyle,
    t: &Tokens,
) -> El {
    row()
        .key(format!("summary-{label}"))
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(icon(ic, 16.0).color(t.text_secondary))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(0.0)
                .child(
                    text(label.to_string())
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                )
                .child(
                    text(value.to_string())
                        .font(value_font)
                        .color(t.text)
                        .wrap(),
                ),
        )
}

fn summary_line(label: &str, value: &str, strong: bool, t: &Tokens) -> El {
    row()
        .w_full()
        .justify_between()
        .center_y()
        .child(
            text(label.to_string())
                .font(if strong {
                    theme::CARD_TITLE
                } else {
                    theme::BODY
                })
                .color(if strong { t.text } else { t.text_secondary }),
        )
        .child(
            text(value.to_string())
                .font(if strong {
                    theme::PRICE_LG
                } else {
                    theme::PRICE
                })
                .color(t.text),
        )
}

fn done_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let Some(order) = flow.order.as_ref() else {
        return (
            col().key("done-missing").grow(1.0).w_full().center().child(
                text("No hay pedido")
                    .font(theme::BODY)
                    .color(t.text_secondary),
            ),
            row().key("done-footer-empty").w_full().px(20.0).pb(20.0),
        );
    };
    let items_count: u32 = order.items.iter().map(|i| i.qty).sum();
    let items_label = match items_count {
        1 => "1 artículo".to_string(),
        n => format!("{n} artículos"),
    };
    let fulfillment = fulfillment_text(order.fulfillment, &order.address, &order.items);

    let mut done_summary = col()
        .key("done-summary")
        .w_full()
        .max_w(460.0)
        .gap(4.0)
        .child(order_timeline(&order.number, "done", t))
        .child(summary_card(
            "Entrega",
            &fulfillment,
            fulfillment_icon(order.fulfillment),
            theme::BODY,
            t,
        ))
        .child(summary_card(
            "Pago",
            &order.payment_note,
            payment_icon(order.payment),
            theme::BODY,
            t,
        ))
        .child(
            col()
                .key("done-totals-card")
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(14.0)
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(summary_line("Subtotal", &format_price(order.subtotal), false, t))
                .child(summary_line(
                    "Envío",
                    &if order.fulfillment == Fulfillment::Delivery {
                        format_price(order.fee)
                    } else {
                        "—".to_string()
                    },
                    false,
                    t,
                ))
                .child(summary_line(
                    "Servicio de plataforma",
                    &format_price(order.service_fee),
                    false,
                    t,
                ))
                .child(el().w_full().h(1.0).fill(t.panel_border))
                .child(summary_line("Total", &format_price(order.total), true, t)),
        );
    if order.fulfillment == Fulfillment::Delivery {
        done_summary = done_summary.child(location::map_panel(s, t, true));
    }

    let mut body = col()
        .key("done-body")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        .gap(10.0)
        .child(
            col()
                .key("done-hero")
                .w_full()
                .items_center()
                .gap(4.0)
                .pt(0.0)
                .child(
                    el().key("done-check-wrap")
                        .size(64.0, 64.0)
                        .center()
                        .child(
                            el().key("done-pulse")
                                .inert()
                                .absolute(-10.0, -10.0)
                                .size(84.0, 84.0)
                                .radius(42.0)
                                .border(1.5, t.success)
                                .border_layout()
                                .sequence(Sequence::new(DONE_PULSE)),
                        )
                        .child(
                            el().key("done-check")
                                .size(64.0, 64.0)
                                .radius(32.0)
                                .fill(t.success_soft)
                                .border(1.0, t.success)
                                .border_layout()
                                .center()
                                .sequence(Sequence::new(DONE_POP))
                                .child(icon(&CHECK_ICON, 28.0).color(t.success)),
                        ),
                )
                .child(
                    text(order.number.clone())
                        .key("order-number")
                        .font(theme::PRODUCT_TITLE)
                        .color(t.text)
                        .align(Align::Center),
                )
                .child(
                    text(format!("{} · {}", items_label, format_price(order.total)))
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .align(Align::Center),
                )
                .child(
                    interactive(
                        row().key("done-copy")
                            .role("button")
                            .label("Copiar número de pedido")
                            .focusable(true)
                            .press_on_return()
                            .focus_ring(2.0, 2.0, t.accent)
                            .h(30.0)
                            .px(12.0)
                            .gap(6.0)
                            .radius(15.0)
                            .center_y()
                            .fill(t.control)
                            .border(1.0, t.panel_border)
                            .border_layout()
                            .hover(t.hover)
                            .hover_fill(t.control_strong)
                            .press(t.press)
                            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                                let Some(number) = state
                                    .flow
                                    .as_ref()
                                    .and_then(|f| f.order.as_ref())
                                    .map(|o| o.number.clone())
                                else {
                                    return;
                                };
                                tx.copy(number);
                                toasts::push(
                                    state,
                                    tx,
                                    "Número copiado",
                                    toasts::ToastKind::Success,
                                );
                            })
                            .child(icon(&COPY_ICON, 13.0).color(t.text_secondary))
                            .child(
                                text("Copiar número")
                                    .font(theme::TAB_LABEL)
                                    .color(t.text),
                            ),
                    ),
                ),
        )
        .child(
            col()
                .key("done-content")
                .w_full()
                .items_center()
                .gap(10.0)
                .child(done_summary),
        );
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
        .px(20.0)
        .pt(10.0)
        .pb(20.0)
        .justify_end()
        .child(
            primary_button("Volver al inicio", t)
                .key("done-close")
                .default_button()
                .on_press(|state: &mut State| {
                    state.flow = None;
                    state.go_to(0);
                }),
        );
    (body, footer)
}

/// Order status timeline preview. `prefix` keeps keys unique between the
/// confirmation summary (`done`) and the Pedidos cards (`order`).
fn order_timeline(number: &str, prefix: &str, t: &Tokens) -> El {
    const STAGES: [&str; 4] = ["Confirmado", "Preparando", "En camino", "Entregado"];
    let mut steps = row()
        .key(format!("{prefix}-timeline-{number}"))
        .w_full()
        .gap(6.0);
    for (idx, label) in STAGES.iter().enumerate() {
        let current = idx == 0;
        steps = steps.child(
            col()
                .key(format!("{prefix}-timeline-step-{number}-{idx}"))
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    el().key(format!("{prefix}-timeline-bar-{number}-{idx}"))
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
    let mut timeline = col()
        .key(format!("{prefix}-status-{number}"))
        .w_full()
        .gap(4.0)
        .child(steps);
    let _ = prefix;
    timeline
}

/// Pedidos section for the Cliente role: orders placed in this session.
pub fn orders_panel(s: &State, t: &Tokens) -> El {
    let mut list = col()
        .key("orders-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        .gap(12.0)
        .pb(4.0);
    list = list.child(
        row()
            .key("orders-head")
            .w_full()
            .center_y()
            .justify_between()
            .child(text("Tus pedidos").font(theme::SECTION_TITLE).color(t.text))
            .child(
                row()
                    .h(24.0)
                    .px(10.0)
                    .radius(12.0)
                    .center_y()
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(
                        text(match s.orders.len() {
                            1 => "1 pedido".to_string(),
                            n => format!("{n} pedidos"),
                        })
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                    ),
            ),
    );
    if s.orders.is_empty() {
        list = list.child(
            col()
                .key("orders-empty")
                .w_full()
                .py(36.0)
                .center()
                .gap(8.0)
                .child(icon(&BAG_ICON, 36.0).color(t.text_secondary))
                .child(
                    text("Sin pedidos todavía")
                        .font(theme::PANEL_TITLE)
                        .color(t.text),
                )
                .child(
                    text("Cuando confirmes un pedido aparecerá aquí con su seguimiento.")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .align(Align::Center)
                        .max_w(320.0)
                        .wrap(),
                )
                .child(control(
                    row()
                        .key("orders-empty-action")
                        .role("button")
                        .label("Explorar productos")
                        .focusable(true)
                        .press_on_return()
                        .focus_ring(2.0, 2.0, t.accent)
                        .h(36.0)
                        .px(14.0)
                        .radius(18.0)
                        .center_y()
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .hover(t.hover)
                        .hover_fill(t.control_strong)
                        .press(t.press)
                        .press_fill(t.control_strong)
                        .on_press(|state: &mut State| state.go_to(1))
                        .child(
                            text("Explorar productos")
                                .font(theme::TAB_LABEL)
                                .color(t.text),
                        ),
                    t,
                )),
        );
    } else {
        for order in &s.orders {
            let tracked = s.order_tracking.as_deref() == Some(order.number.as_str());
            let count: u32 = order.items.iter().map(|i| i.qty).sum();
            let mut names = col().key("order-names").gap(3.0);
            for item in order.items.iter().take(3) {
                let product = &catalog::products()[item.product_idx];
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
            let reorder_number = order.number.clone();
            let reorder_total = order.total;
            let reorder = control(
                row()
                    .key(format!("reorder-{}", order.number))
                    .role("button")
                    .label(format!("Volver a pedir el pedido {}", order.number))
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.accent)
                    .h(30.0)
                    .px(12.0)
                    .gap(6.0)
                    .radius(15.0)
                    .center_y()
                    .fill(t.panel)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .hover(t.hover)
                    .press(t.press)
                    .hover_fill(t.control_strong)
                    .press_fill(t.control_strong)
                    .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                        state.cart.extend(reorder_items.iter().cloned());
                        state.flow = Some(Flow::default());
                        toasts::push(
                            state,
                            tx,
                            "Pedido agregado al carrito",
                            toasts::ToastKind::Success,
                        );
                        crate::notifications::push(
                            state,
                            tx,
                            "Pedido reenviado al carrito",
                            format!("{} · {}", reorder_number, format_price(reorder_total)),
                            crate::notifications::NoticeKind::Order,
                        );
                        let target = if state.cart.is_empty() {
                            "cart-close"
                        } else {
                            "cart-next"
                        };
                        let ring = tx.focus_visible();
                        tx.focus_when_shown(target, ring);
                    })
                    .child(icon(&REPEAT_ICON, 13.0).color(t.text))
                    .child(text("Volver a pedir").font(theme::TAB_LABEL).color(t.text)),
                t,
            );
            let track_number = order.number.clone();
            let track = control(
                row()
                    .key(format!("track-{}", order.number))
                    .role("button")
                    .label(format!("Ver seguimiento del pedido {}", order.number))
                    .checked(tracked)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.accent)
                    .h(30.0)
                    .px(12.0)
                    .gap(6.0)
                    .radius(15.0)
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
                    .press_fill(if tracked {
                        t.accent_soft
                    } else {
                        t.control_strong
                    })
                    .on_press(move |state: &mut State| {
                        state.order_tracking = Some(track_number.clone());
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
                t,
            );
            let status_pill = row()
                .h(20.0)
                .px(7.0)
                .radius(10.0)
                .center_y()
                .fill(t.control_strong)
                .child(text("Confirmado").font(theme::CHIP_SUB).color(t.text));
            let meta = row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(icon(fulfillment_icon(order.fulfillment), 13.0).color(t.text_secondary))
                .child(
                    text(format!(
                        "{} · {} · {count} art.",
                        order.fulfillment.label(),
                        order.payment.label()
                    ))
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .truncate(),
                );
            list = list.child(
                col()
                    .key(format!("order-{}", order.number))
                    .w_full()
                    .padding(14.0)
                    .gap(10.0)
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, if tracked { t.accent } else { t.panel_border })
                    .border_layout()
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .gap(8.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(
                                        text(order.number.clone())
                                            .font(theme::CARD_TITLE)
                                            .color(t.text),
                                    )
                                    .child(status_pill),
                            )
                            .child(
                                text(format_price(order.total))
                                    .font(theme::PRICE)
                                    .color(t.text),
                            ),
                    )
                    .child(meta)
                    .child(el().w_full().h(1.0).fill(t.panel_border))
                    .child(names)
                    .child(order_timeline(&order.number, "order", t))
                    .child(el().w_full().h(1.0).fill(t.panel_border))
                    .child(
                        row()
                            .key(format!("order-actions-{}", order.number))
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .justify_end()
                            .child(reorder)
                            .child(track),
                    ),
            );
        }
    }
    panel_shell("panel-left", t).child(list)
}
