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
    Align, Autofill, Beat, Color, Easing, El, FileDialogOptions, Icon, InputMode, ScrollSpec,
    Sequence, SurfaceFit, TextEdit, TextStyle, col, el, icon, row, text, text_input,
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

/// Pre-checkout display fallbacks only. Once the payment step asks LUMON for a
/// quote, every subtotal, delivery fee and total comes from the API.
const DELIVERY_FEE: i64 = 1_500;
/// Display fallback before the server quote includes the platform service fee.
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
    /// Active catalog position. Historical lines use usize::MAX after removal.
    pub product_idx: usize,
    /// Stable server product id when known; survives catalog reloads and is the
    /// preferred identity for cart, orders and recommendations.
    pub product_id: String,
    pub qty: u32,
    pub choices: Vec<(String, i64)>,
    pub unit_price: i64,
}

impl CartItem {
    /// Resolves the current catalog position by stable product id when known;
    /// historical rows without an id keep their validated positional index.
    pub fn resolved_index(&self) -> Option<usize> {
        if !self.product_id.is_empty() {
            return catalog::product_index_by_id(&self.product_id);
        }
        (self.product_idx < catalog::products().len()).then_some(self.product_idx)
    }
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

#[derive(Clone, Debug)]
pub struct ReceiptProof {
    pub file_name: String,
    pub mime_type: String,
    pub base64: String,
}

/// One cart line as the API needs it, captured on the UI thread.
#[derive(Clone, Debug)]
pub struct RemoteOrderItem {
    pub product_name: String,
    pub business_name: String,
    pub choices: Vec<String>,
    pub quantity: u32,
}

/// Result of syncing the desktop cart to LUMON and quoting the checkout.
#[derive(Clone, Debug)]
pub struct PreparedCheckout {
    pub business_id: String,
    pub business_name: String,
    pub location_id: Option<String>,
    pub address_id: Option<String>,
    pub quote_id: Option<String>,
    pub total_minor: i64,
    pub subtotal_minor: i64,
    pub delivery_fee_minor: i64,
    pub sinpe_recipient: Option<String>,
    pub sinpe_phone: Option<String>,
    pub sinpe_available: bool,
    pub cash_locked: bool,
    pub cash_required: u32,
    pub confirmed_sinpe: u32,
    pub wait_ms: u64,
    pub prepared_at_ms: u128,
    pub address_summary: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PrepareCheckoutRequest {
    pub fulfilment: Fulfillment,
    pub address: String,
    pub user_location: Option<(String, f32, f32)>,
    pub items: Vec<RemoteOrderItem>,
}

#[derive(Clone, Debug)]
pub struct RemoteOrderRequest {
    pub fulfilment: Fulfillment,
    pub payment: Payment,
    pub address: String,
    pub sinpe_ref: String,
    pub receipt: Option<ReceiptProof>,
    pub items: Vec<RemoteOrderItem>,
    pub client_request_id: String,
    pub proof_id: Option<String>,
    pub prepared: PreparedCheckout,
}

pub struct Flow {
    pub step: Step,
    pub fulfillment: Fulfillment,
    pub payment: Payment,
    pub address: TextEdit,
    pub sinpe_ref: TextEdit,
    pub order: Option<PlacedOrder>,
    pub prepared: Option<PreparedCheckout>,
    pub preparing: bool,
    pub prepare_error: Option<String>,
    pub receipt: Option<ReceiptProof>,
    pub receipt_error: Option<String>,
    pub submitting: bool,
    pub submit_error: Option<String>,
    pub client_request_id: Option<String>,
    pub proof_id: Option<String>,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            step: Step::Cart,
            fulfillment: Fulfillment::Pickup,
            payment: Payment::Sinpe,
            address: TextEdit::default(),
            sinpe_ref: TextEdit::default(),
            order: None,
            prepared: None,
            preparing: false,
            prepare_error: None,
            receipt: None,
            receipt_error: None,
            submitting: false,
            submit_error: None,
            client_request_id: None,
            proof_id: None,
        }
    }
}

pub fn cart_count(s: &State) -> u32 {
    s.cart.iter().map(|i| i.qty).sum()
}

/// Snapshot of the local cart in the names the API resolves to product/option ids.
pub fn remote_order_items(s: &State) -> Vec<RemoteOrderItem> {
    s.cart
        .iter()
        .filter_map(|item| {
            let items = catalog::products();
            let product = items.get(item.resolved_index()?)?;
            Some(RemoteOrderItem {
                product_name: product.name.to_string(),
                business_name: product.business.to_string(),
                choices: item.choices.iter().map(|(name, _)| name.clone()).collect(),
                quantity: item.qty,
            })
        })
        .collect()
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn receipt_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn receipt_from_handle(file_name: String, bytes: &[u8]) -> Result<ReceiptProof, String> {
    if bytes.is_empty() || bytes.len() > 5 * 1024 * 1024 {
        return Err("El comprobante debe pesar menos de 5 MB.".to_string());
    }
    let mime_type = receipt_mime(bytes)
        .ok_or_else(|| "Formato no compatible. Usa una imagen PNG, JPG o WebP.".to_string())?;
    Ok(ReceiptProof {
        file_name,
        mime_type: mime_type.to_string(),
        base64: base64_encode(bytes),
    })
}

pub fn prepare_payment(state: &mut State) {
    let items = remote_order_items(state);
    let user_location = state
        .user_location
        .as_ref()
        .map(|location| (location.label.clone(), location.lat, location.lng));
    let Some(flow) = state.flow.as_mut() else {
        return;
    };
    flow.prepared = None;
    flow.preparing = false;
    flow.prepare_error = None;
    flow.receipt_error = None;
    flow.submit_error = None;
    flow.client_request_id = None;
    flow.proof_id = None;
    let fulfilment = flow.fulfillment;
    let address = flow.address.text.trim().to_string();
    crate::cloud::prepare_checkout(state, fulfilment, address, user_location, items);
}

pub fn finish_remote_order(
    s: &mut State,
    tx: &mut rune::Tx,
    reference: String,
    total: i64,
    subtotal: i64,
    fee: i64,
    service_fee: i64,
) {
    let Some(flow) = s.flow.as_mut() else {
        return;
    };
    flow.submitting = false;
    flow.submit_error = None;
    let items = s.cart.clone();
    let fulfillment = flow.fulfillment;
    let payment = flow.payment;
    let address = flow.address.text.trim().to_string();
    let payment_note = payment_summary(flow);
    let order = PlacedOrder {
        number: reference.clone(),
        items,
        fulfillment,
        payment,
        address,
        payment_note,
        subtotal,
        fee,
        service_fee,
        total,
    };
    s.orders.insert(0, order.clone());
    s.cart.clear();
    crate::notifications::push(
        s,
        tx,
        "Pedido confirmado",
        format!("{} · {}", order.number, format_price(order.total)),
        crate::notifications::NoticeKind::Order,
    );
    if fulfillment == Fulfillment::Delivery {
        s.active_order = Some(crate::ActiveOrder);
        s.chat_collapsed = false;
    }
    if let Some(flow) = s.flow.as_mut() {
        flow.order = Some(order);
        flow.step = Step::Done;
        flow.client_request_id = None;
        flow.proof_id = None;
    }
}

pub fn fail_remote_order(s: &mut State, message: String, proof_id: Option<String>) {
    if let Some(flow) = s.flow.as_mut() {
        flow.submitting = false;
        flow.submit_error = Some(message);
        if proof_id.is_some() {
            flow.proof_id = proof_id;
        }
    }
}

pub fn cart_subtotal(s: &State) -> i64 {
    s.cart.iter().map(|i| i.unit_price * i.qty as i64).sum()
}

fn business_index(name: &str) -> Option<usize> {
    catalog::businesses().iter().position(|b| b.name == name)
}

/// Unique businesses in an order, sorted for a stable list.
fn order_business_names(items: &[CartItem]) -> Vec<String> {
    let mut names: Vec<String> = items
        .iter()
        .filter_map(|item| {
            item.resolved_index()
                .and_then(|idx| catalog::products().get(idx).map(|p| p.business.clone()))
        })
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
        .focus_ring(2.0, 2.0, t.focus)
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
            .h(32.0)
            .pl(5.0)
            .pr(9.0)
            .gap(6.0)
            .radius(16.0)
            .continuous_corners()
            .center_y()
            .backdrop_blur(rune::BackdropBlur::new(14.0).saturate(1.3).contrast(1.01))
            .fill(t.control.alpha(0.74))
            .border(1.0, t.control_border.alpha(0.65))
            .border_layout()
            .shadow(1.0, 4.0, theme::shadow(t).alpha(0.42))
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                state.flow = Some(Flow::default());
                let ring = tx.focus_visible();
                tx.focus_when_shown(if count > 0 { "cart-next" } else { "cart-close" }, ring);
            })
            .child(
                el().size(24.0, 24.0)
                    .radius(8.0)
                    .shrink()
                    .center()
                    .fill(t.accent_soft)
                    .border(1.0, t.accent_border.alpha(0.45))
                    .border_layout()
                    .child(icon(&BAG_ICON, 13.0).color(t.accent_text)),
            )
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
                .border(1.0, t.accent_hover)
                .border_layout()
                .shadow(2.0, 6.0, t.accent.alpha(0.45))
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
            .size(32.0, 32.0)
            .radius(16.0)
            .continuous_corners()
            .center()
            .backdrop_blur(rune::BackdropBlur::new(12.0).saturate(1.3))
            .fill(t.control.alpha(0.78))
            .border(1.0, t.control_border.alpha(0.65))
            .border_layout()
            .shadow(1.0, 4.0, theme::shadow(t).alpha(0.42))
            .hover(t.hover)
            .press(t.press)
            .child(icon(&X_ICON, 15.0).color(t.text)),
        t,
    )
}

fn primary_button(label: &str, t: &Tokens) -> El {
    let button = control(
        row()
            .role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(20.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .continuous_corners()
            .center_y()
            .fill(t.accent)
            .border(1.0, t.accent_hover)
            .border_layout()
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .shadow(
                2.0,
                10.0,
                if t.canvas.luminance() < 0.5 {
                    t.accent.alpha(0.30)
                } else {
                    t.accent.alpha(0.20)
                },
            )
            .child(
                text(label.to_string())
                    .font(theme::BUTTON)
                    .color(t.on_accent),
            ),
        t,
    );
    crate::rune_fx::plastic(button)
}

fn primary_button_with(label: &str, ic: &'static Icon, after: bool, t: &Tokens) -> El {
    let mut button = row()
        .role("button")
        .label(label)
        .focusable(true)
        .h(44.0)
        .px(20.0)
        .gap(8.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .continuous_corners()
        .center_y()
        .fill(t.accent)
        .border(1.0, t.accent_hover)
        .border_layout()
        .shadow(
            2.0,
            10.0,
            if t.canvas.luminance() < 0.5 {
                t.accent.alpha(0.30)
            } else {
                t.accent.alpha(0.20)
            },
        )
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
    crate::rune_fx::plastic(control(button, t))
}

fn secondary_button(label: &str, t: &Tokens) -> El {
    let button = control(
        row()
            .role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(18.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .continuous_corners()
            .center_y()
            .fill(t.control)
            .border(1.0, t.control_border)
            .border_layout()
            .shadow(1.0, 4.0, theme::shadow(t).alpha(0.42))
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .child(text(label.to_string()).font(theme::BUTTON).color(t.text)),
        t,
    );
    crate::rune_fx::plastic(button)
}

fn secondary_button_with(label: &str, ic: &'static Icon, t: &Tokens) -> El {
    let button = control(
        row()
            .role("button")
            .label(label)
            .focusable(true)
            .h(44.0)
            .px(16.0)
            .gap(6.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .continuous_corners()
            .center_y()
            .fill(t.control)
            .border(1.0, t.control_border)
            .border_layout()
            .shadow(1.0, 4.0, theme::shadow(t).alpha(0.42))
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .press_fill(t.control_strong)
            .child(icon(ic, 15.0).color(t.text))
            .child(text(label.to_string()).font(theme::BUTTON).color(t.text)),
        t,
    );
    crate::rune_fx::plastic(button)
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
        t.accent_text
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
        .radius(crate::ui::CONTROL_RADIUS)
        .center_y()
        .fill(if selected { t.accent_soft } else { t.panel })
        .border(1.0, if selected { t.accent_border } else { t.control_border })
        .border_layout();
    if disabled {
        pill = pill.disabled(true);
    } else {
        pill = pill
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_soft
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_soft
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
    let fg = if selected { t.accent_text } else { t.text };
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
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .justify_center()
            .fill(if selected { t.accent_soft } else { t.control })
            .border(1.0, if selected { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_soft
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_soft
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(icon(if selected { &crate::icons::CHECK_ICON } else { ic }, 16.0).color(fg))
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
    let photo = s.photos.as_ref().and_then(|p| p.product_large(view.idx));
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
        .map(|(_, group)| group.name.as_str());
    let shops = catalog::businesses();
    let business: Option<&Business> = crate::index::product_business(view.idx).and_then(|i| shops.get(i));
    let city = business.map(|b| b.city.as_str()).unwrap_or("Limón");
    let prep = business.map(|b| b.prep_minutes).unwrap_or(25);
    let availability = match business.and_then(|b| b.is_open) {
        Some(true) => " · Abierto",
        Some(false) => " · Cerrado",
        None => "",
    };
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
            text(product.name.clone())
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
                    text(product.description.clone())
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
            .child(text(group.name.clone()).font(theme::CARD_TITLE).color(t.text));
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
                            product_id: catalog::remote_product(view.idx)
                                .map(|(id, _)| id)
                                .unwrap_or_default(),
                            qty: view.qty,
                            choices,
                            unit_price: unit,
                        });
                        toasts::push(state, tx, "Agregado al carrito", toasts::ToastKind::Success);
                        crate::cloud::record_personalization_feedback(
                            state,
                            view.idx,
                            crate::personalization::InteractionKind::AddToCart,
                        );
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
                .radius(crate::ui::CONTROL_RADIUS)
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

    let is_fav = s.is_favorite(view.idx);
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
            .size(32.0, 32.0)
            .radius(15.0)
            .center()
            .fill(if is_fav { t.accent_soft } else { t.control })
            .border(1.0, if is_fav { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                let Some(view) = state.product_view.as_ref() else {
                    return;
                };
                let idx = view.idx;
                if state.toggle_favorite(idx) {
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
                    text(format!("{} · {city}{availability}", product.business))
                        .key("product-business")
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
        .child(photo_el(photo.as_ref(), t))
        .child(photo_caption);

    let dialog = row()
        .key("product-dialog")
        .role("dialog")
        .label("Ventana de producto")
        .w(780.0)
        .h(540.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(if s.experimental_glass {
            t.panel.alpha(0.90)
        } else {
            t.panel
        })
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 44.0, theme::shadow(t))
        .clip_rounded(crate::ui::DIALOG_RADIUS)
        .modal_tx(true, |state: &mut State, _tx| state.product_view = None)
        .on_escape(|state: &mut State, _tx| state.product_view = None)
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
        .backdrop_blur(rune::BackdropBlur::new(16.0))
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
    let (_, title) = step_title(flow);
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
            if current < 4 {
                head = head.child(text(format!("Paso {} de 4", current + 1)).font(theme::CAPTION).color(t.text_secondary));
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
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(if s.experimental_glass {
            t.panel.alpha(0.90)
        } else {
            t.panel
        })
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 44.0, theme::shadow(t))
        .clip_rounded(crate::ui::DIALOG_RADIUS)
        .modal_tx(true, |state: &mut State, _tx| state.flow = None)
        .on_escape(|state: &mut State, _tx| state.flow = None)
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
        .backdrop_blur(rune::BackdropBlur::new(16.0))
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
            let Some(product_idx) = item.resolved_index() else {
                continue;
            };
            let product = &catalog::products()[product_idx];
            let photo = s.photos.as_ref().and_then(|p| p.product(product_idx));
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
                    text(product.name.clone())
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
                            .child(photo_el(photo.as_ref(), t)),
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
                            .focus_ring(2.0, 2.0, t.focus)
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
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .fill(bg)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.focus)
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
                                .child(photo_el(photo.as_ref(), t)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(biz.name.clone())
                                        .font(theme::CARD_TITLE)
                                        .color(t.text)
                                        .truncate(),
                                )
                                .child(
                                    text(biz.address.clone())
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
                    prepare_payment(state);
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("pay-next", ring);
                }),
        );
    (body, footer)
}

fn payment_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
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
        .radius(crate::ui::CONTROL_RADIUS)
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
                            flow.submit_error = None;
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
                            flow.submit_error = None;
                        }
                    },
                ))
                .child(card_disabled),
        );

    if flow.preparing {
        body = body.child(
            text("Preparando tu pedido con el negocio…")
                .key("payment-preparing")
                .font(theme::BODY)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    if let Some(error) = flow.prepare_error.as_ref() {
        body = body.child(
            row()
                .key("payment-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }

    if sinpe_active {
        let mut sinpe = col()
            .key("sinpe-card")
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(icon(&WALLET_ICON, 15.0).color(t.text_secondary))
                    .child(
                        text("Pago con SINPE Móvil")
                            .font(theme::CARD_TITLE)
                            .color(t.text),
                    ),
            );
        if let Some(prepared) = &flow.prepared {
            if let (Some(name), Some(phone)) =
                (&prepared.sinpe_recipient, &prepared.sinpe_phone)
            {
                sinpe = sinpe
                    .child(
                        text(format!("Transfiere a {name}"))
                            .key("sinpe-recipient")
                            .font(theme::BODY)
                            .color(t.text)
                            .wrap(),
                    )
                    .child(
                        text(format!(
                            "SINPE Móvil · {phone} · ₡{}",
                            crate::home::format_price(
                                prepared.total_minor - prepared.delivery_fee_minor
                            )
                        ))
                        .key("sinpe-destination")
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .wrap(),
                    );
            } else if !prepared.sinpe_available {
                sinpe = sinpe.child(
                    text("El negocio no tiene SINPE Móvil configurado.")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .wrap(),
                );
            }
        }
        sinpe = sinpe
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(field_label("Referencia o comprobante", t))
                    .child(field_capsule(
                        "sinpe-ref",
                        "Referencia o comprobante",
                        "Número de comprobante (opcional)",
                        t,
                        &flow.sinpe_ref,
                        t.panel,
                        None,
                        |state| state.flow.as_mut().map(|f| &mut f.sinpe_ref),
                        FieldTweak::default(),
                    )),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        secondary_button("Adjuntar comprobante", t)
                            .key("sinpe-receipt")
                            .on_press(|_state: &mut State, tx: &mut rune::Tx| {
                                let options = FileDialogOptions {
                                    title: "Comprobante SINPE".into(),
                                    ..Default::default()
                                }
                                .filter("Imágenes", &["png", "jpg", "jpeg", "webp"]);
                                tx.pick_file(options, |state: &mut State, result, _tx| {
                                    let Some(flow) = state.flow.as_mut() else {
                                        return;
                                    };
                                    match result {
                                        Ok(Some(handle)) => {
                                            let name = handle.name().to_string();
                                            match handle.read_bytes() {
                                                Ok(bytes) => {
                                                    match receipt_from_handle(name, &bytes) {
                                                        Ok(proof) => {
                                                            flow.receipt = Some(proof);
                                                            flow.receipt_error = None;
                                                            flow.submit_error = None;
                                                            flow.client_request_id = None;
                                                            flow.proof_id = None;
                                                        }
                                                        Err(error) => {
                                                            flow.receipt_error = Some(error);
                                                        }
                                                    }
                                                }
                                                Err(_) => {
                                                    flow.receipt_error = Some(
                                                        "No se pudo leer el archivo seleccionado."
                                                            .to_string(),
                                                    );
                                                }
                                            }
                                        }
                                        Ok(None) => {}
                                        Err(error) => {
                                            flow.receipt_error = Some(format!(
                                                "No se pudo abrir el selector: {}",
                                                error.0
                                            ));
                                        }
                                    }
                                });
                            }),
                    )
                    .child(match &flow.receipt {
                        Some(receipt) => text(receipt.file_name.clone())
                            .key("sinpe-receipt-name")
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate(),
                        None => text("PNG, JPG o WebP · máx. 5 MB")
                            .font(theme::CAPTION)
                            .color(t.text_secondary),
                    }),
            );
        if let Some(error) = &flow.receipt_error {
            sinpe = sinpe.child(
                text(error.clone())
                    .key("sinpe-receipt-error")
                    .font(theme::CAPTION)
                    .color(t.danger)
                    .wrap(),
            );
        }
        sinpe = sinpe.child(
            text("El comprobante se envía al negocio para verificar tu pago.")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        );
        body = body.child(sinpe);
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
        if let Some(prepared) = flow.prepared.as_ref().filter(|p| p.cash_locked) {
            body = body.child(
                row()
                    .key("cash-locked-note")
                    .role("alert")
                    .w_full()
                    .px(12.0)
                    .py(9.0)
                    .radius(12.0)
                    .fill(t.danger_soft)
                    .border(1.0, t.danger)
                    .border_layout()
                    .child(
                        text(format!(
                            "El efectivo se desbloquea después de {} pagos SINPE confirmados en este negocio (llevas {}).",
                            prepared.cash_required, prepared.confirmed_sinpe
                        ))
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                    ),
            );
        }
    }
    if let Some(error) = flow.submit_error.as_ref() {
        body = body.child(
            row()
                .key("payment-submit-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }

    let payment_blocked = flow.preparing
        || flow.prepare_error.is_some()
        || flow.prepared.is_none()
        || (flow.payment == Payment::Cash
            && flow.prepared.as_ref().is_some_and(|p| p.cash_locked))
        || (flow.payment == Payment::Sinpe
            && (flow.receipt.is_none()
                || !flow
                    .prepared
                    .as_ref()
                    .is_some_and(|p| p.sinpe_available)));
    let next = primary_button_with("Revisar pedido", &ARROW_RIGHT_ICON, true, t)
        .key("pay-next")
        .default_button();
    let next = if payment_blocked {
        next.disabled(true)
    } else {
        next.on_press(|state: &mut State, tx: &mut rune::Tx| {
            if state
                .flow
                .as_ref()
                .is_some_and(|f| f.preparing || f.prepared.is_none())
            {
                return;
            }
            if let Some(flow) = state.flow.as_mut() {
                flow.step = Step::Review;
                flow.submit_error = None;
            }
            let ring = tx.focus_visible();
            tx.focus_when_shown("order-confirm", ring);
        })
    };
    let _ = s;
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
                        flow.prepared = None;
                        flow.preparing = false;
                        flow.prepare_error = None;
                        flow.receipt_error = None;
                        flow.submit_error = None;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("ful-next", ring);
                }),
        )
        .child(next);
    (body, footer)
}
fn payment_summary(flow: &Flow) -> String {
    match flow.payment {
        Payment::Sinpe => {
            let mut parts: Vec<String> = vec!["SINPE Móvil".to_string()];
            if let Some(prepared) = flow.prepared.as_ref() {
                if let Some(name) = prepared.sinpe_recipient.as_deref() {
                    parts.push(name.to_string());
                }
                if let Some(phone) = prepared.sinpe_phone.as_deref() {
                    parts.push(phone.to_string());
                }
            }
            let reference = flow.sinpe_ref.text.trim();
            if !reference.is_empty() {
                parts.push(format!("Ref. {reference}"));
            }
            parts.join(" · ")
        }
        Payment::Cash => "Efectivo".to_string(),
    }
}

fn review_step(s: &State, flow: &Flow, t: &Tokens) -> (El, El) {
    let prepared = flow.prepared.as_ref();
    let subtotal = prepared.map(|p| p.subtotal_minor).unwrap_or_else(|| cart_subtotal(s));
    let fee = prepared
        .map(|p| p.delivery_fee_minor)
        .unwrap_or(if flow.fulfillment == Fulfillment::Delivery {
            DELIVERY_FEE
        } else {
            0
        });
    let total = prepared
        .map(|p| p.total_minor)
        .unwrap_or(subtotal + fee + SERVICE_FEE);
    let service_fee = (total - subtotal - fee).max(0);
    let shipping = if flow.fulfillment == Fulfillment::Pickup {
        "-".to_string()
    } else {
        format_price(fee)
    };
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
        .child(
            text("Tu pedido se enviará al negocio al confirmar. El total lo calcula LUMON.")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(section_label("Artículos", t));

    let mut items = col().key("review-items").w_full().gap(10.0);
    for (idx, item) in s.cart.iter().enumerate() {
        if idx > 0 {
            items = items.child(el().w_full().h(1.0).fill(t.panel_border));
        }
        let Some(product_idx) = item.resolved_index() else {
            continue;
        };
        let product = &catalog::products()[product_idx];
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
                text(format!("{} x {}", item.qty, product.name))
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
                    &format_price(service_fee),
                    false,
                    t,
                ))
                .child(el().w_full().h(1.0).fill(t.panel_border))
                .child(summary_line("Total", &format_price(total), true, t)),
        );
    if let Some(error) = flow.submit_error.as_ref() {
        body = body.child(
            row()
                .key("review-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }

    let confirm = if flow.submitting {
        primary_button_with("Enviando pedido…", &CHECK_ICON, false, t)
            .key("order-confirm")
            .default_button()
            .disabled(true)
    } else {
        primary_button_with("Confirmar pedido", &CHECK_ICON, false, t)
            .key("order-confirm")
            .default_button()
            .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                let Some(flow) = state.flow.as_mut() else {
                    return;
                };
                if flow.submitting {
                    return;
                }
                if flow.prepared.is_none() || flow.preparing {
                    flow.submit_error =
                        Some("El pedido aún no está listo. Vuelve al paso de pago.".to_string());
                    return;
                }
                flow.submitting = true;
                flow.submit_error = None;
                crate::cloud::place_remote_order(state);
            })
    };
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
                        if flow.submitting {
                            return;
                        }
                        flow.step = Step::Payment;
                        flow.submit_error = None;
                        flow.client_request_id = None;
                        flow.proof_id = None;
                    }
                    let ring = tx.focus_visible();
                    tx.focus_when_shown("pay-next", ring);
                }),
        )
        .child(confirm);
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
        .child(order_timeline(&order.number, order.fulfillment, "done", t))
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
                            .focus_ring(2.0, 2.0, t.focus)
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
        text("Pedido enviado al negocio. Código de seguimiento LUMON.")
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
fn order_timeline(number: &str, fulfillment: Fulfillment, prefix: &str, t: &Tokens) -> El {
    let stages = match fulfillment {
        Fulfillment::Pickup => ["Confirmado", "Preparando", "Listo para retirar", "Retirado"],
        Fulfillment::Delivery => ["Confirmado", "Preparando", "En camino", "Entregado"],
    };
    let mut steps = row()
        .key(format!("{prefix}-timeline-{number}"))
        .w_full()
        .gap(6.0);
    for (idx, label) in stages.iter().enumerate() {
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
                        .focus_ring(2.0, 2.0, t.focus)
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
                let name = item
                    .resolved_index()
                    .and_then(|idx| catalog::products().get(idx).map(|p| p.name.clone()))
                    .unwrap_or_else(|| "Producto no disponible".to_owned());
                names = names.child(
                    text(format!("{} × {}", item.qty, name))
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
            let reorder_items: Vec<CartItem> = order
                .items
                .iter()
                .filter_map(|item| {
                    let idx = item.resolved_index()?;
                    let mut item = item.clone();
                    item.product_idx = idx;
                    Some(item)
                })
                .collect();
            let can_reorder = reorder_items.len() == order.items.len();
            let reorder_number = order.number.clone();
            let reorder_total = order.total;
            let reorder = control(
                row()
                    .key(format!("reorder-{}", order.number))
                    .disabled(!can_reorder)
                    .help(if can_reorder { "Volver a pedir" } else { "Hay productos que ya no están disponibles" })
                    .role("button")
                    .label(format!("Volver a pedir el pedido {}", order.number))
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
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
                        if !can_reorder { return; }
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
                    .focus_ring(2.0, 2.0, t.focus)
                    .h(30.0)
                    .px(12.0)
                    .gap(6.0)
                    .radius(15.0)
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
                    .border(1.0, if tracked { t.accent_border } else { t.control_border })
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
                    .child(order_timeline(&order.number, order.fulfillment, "order", t))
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
