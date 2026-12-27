//! Shared marketplace cards/pieces used by Home, Explorar, Storefront and Deals.

use rune::{El, SurfaceFit, col, el, icon, row, spacer, text};

use crate::State;
use crate::catalog::Product;
use crate::home::{format_price, image_el};
use crate::icons::{HEART_ICON, PLUS_ICON};
use crate::notifications::{self, NoticeKind};
use crate::shop::CartItem;
use crate::theme::{self, Tokens};
use crate::toasts::{self, ToastKind};
use crate::view::interactive;

pub const PRODUCT_CARD_H: f32 = 228.0;
pub const PRODUCT_CARD_W: f32 = 212.0;
pub const PRODUCT_PHOTO_H: f32 = 124.0;

pub struct ProductCardOptions {
    /// `product` → `product-{idx}` / `product-photo`; `storefront-product` →
    /// `storefront-product-{idx}` / `storefront-product-photo`.
    pub key_prefix: &'static str,
    pub fill: bool,
    pub show_category: bool,
    pub fixed_width: bool,
}

impl ProductCardOptions {
    pub fn grid(key_prefix: &'static str) -> Self {
        Self {
            key_prefix,
            fill: true,
            show_category: true,
            fixed_width: false,
        }
    }

    pub fn fixed(key_prefix: &'static str) -> Self {
        Self {
            key_prefix,
            fill: false,
            show_category: true,
            fixed_width: true,
        }
    }

    pub fn storefront() -> Self {
        Self {
            key_prefix: "storefront-product",
            fill: true,
            show_category: false,
            fixed_width: false,
        }
    }
}

fn photo_scrim(top: f32, height: f32, t: &Tokens) -> El {
    el().inert()
        .absolute(0.0, top)
        .w_full()
        .h(height)
        .linear_gradient(
            0.0,
            [
                (0.0, t.panel.alpha(0.50)),
                (0.55, t.panel.alpha(0.20)),
                (1.0, t.panel.alpha(0.0)),
            ],
        )
}

fn photo_key(prefix: &'static str) -> &'static str {
    if prefix == "storefront-product" {
        "storefront-product-photo"
    } else {
        "product-photo"
    }
}

/// Quiet product card: photo, name, business, price, optional options count.
/// Keeps `fav-{idx}` and `quick-add-{idx}` controls; no repeated promo/options
/// overlays on the photo.
pub fn product_card(
    s: &State,
    idx: usize,
    p: &Product,
    t: &Tokens,
    options: ProductCardOptions,
) -> El {
    let price = format_price(p.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let favorite = s.favorites.contains(&idx);
    let has_options = !p.options.is_empty();
    let option_count: usize = p.options.iter().map(|group| group.choices.len()).sum();
    let quick_price = p.price;

    let fav_label = if favorite {
        format!("Quitar de favoritos: {}", p.name)
    } else {
        format!("Guardar en favoritos: {}", p.name)
    };
    let fav_name = p.name.to_string();
    let fav_business = p.business.to_string();
    let heart = interactive(
        el().key(format!("fav-{idx}"))
            .role("button")
            .label(fav_label.clone())
            .help(fav_label)
            .checked(favorite)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .hover_alone()
            .pin(None, Some(8.0), Some(8.0), None)
            .size(32.0, 32.0)
            .radius(16.0)
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .press_scale(0.9)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if let Some(pos) = state.favorites.iter().position(|saved| *saved == idx) {
                    state.favorites.remove(pos);
                    toasts::push(state, tx, "Quitado de favoritos", ToastKind::Info);
                } else {
                    state.favorites.push(idx);
                    toasts::push(state, tx, "Guardado en favoritos", ToastKind::Success);
                    notifications::push(
                        state,
                        tx,
                        "Guardado en favoritos",
                        format!("{fav_name} · {fav_business}"),
                        NoticeKind::Favorite,
                    );
                }
            })
            .child(icon(if favorite { &crate::icons::CHECK_ICON } else { &HEART_ICON }, 15.0).color(if favorite {
                t.danger
            } else {
                t.text_secondary
            })),
    );

    let quick_label = if has_options {
        format!("Elegir opciones de {}", p.name)
    } else {
        format!("Agregar {} al carrito", p.name)
    };
    let quick_add = interactive(
        el().key(format!("quick-add-{idx}"))
            .role("button")
            .label(quick_label.clone())
            .help(quick_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .hover_alone()
            .pin(None, None, Some(8.0), Some(8.0))
            .size(32.0, 32.0)
            .radius(16.0)
            .center()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .press_scale(0.92)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if has_options {
                    state.open_product(idx);
                } else {
                    state.cart.push(CartItem {
                        product_idx: idx,
                        qty: 1,
                        choices: Vec::new(),
                        unit_price: quick_price,
                    });
                    toasts::push(state, tx, "Agregado al carrito", ToastKind::Success);
                }
            })
            .child(icon(&PLUS_ICON, 14.0).color(t.on_accent)),
    );

    let mut card_label = format!("{} — {} — {}", p.name, p.business, price);
    if has_options {
        card_label.push_str(&format!(" — {option_count} opciones"));
    }

    let caption = if options.show_category && !p.category.eq_ignore_ascii_case(p.name) {
        format!("{} · {}", p.business, p.category)
    } else {
        p.business.to_owned()
    };
    let mut meta = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(10.0)
        .gap(2.0)
        .child(
            text(p.name)
                .font(theme::CARD_TITLE)
                .color(t.text)
                .wrap()
                .max_lines(2)
                .help_when_truncated(p.name),
        )
        .child(
            text(caption.clone())
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .truncate()
                .help_when_truncated(caption),
        )
        .child(spacer());
    let mut price_row = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(6.0)
        .child(text(price.clone()).font(theme::PRICE).color(t.text));
    if has_options {
        price_row = price_row.child(
            text(format!("{option_count} opciones"))
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );
    }
    meta = meta.child(price_row);

    let mut card = col()
        .key(format!("{}-{idx}", options.key_prefix))
        .role("button")
        .label(card_label)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus)
        .min_w(0.0)
        .h(PRODUCT_CARD_H)
        .radius(crate::ui::CARD_RADIUS)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(14.0)
        .hover(t.hover)
        .hover_fill(t.control_strong)
        .press(t.press)
        .on_press(move |state: &mut State| {
            state.open_product(idx);
        })
        .child(
            el().key(photo_key(options.key_prefix))
                .w_full()
                .h(PRODUCT_PHOTO_H)
                .corners([14.0, 14.0, 0.0, 0.0])
                .clip_rounded(14.0)
                .child(image_el(photo.as_ref(), t))
                .child(photo_scrim(PRODUCT_PHOTO_H - 64.0, 64.0, t))
                .child(heart)
                .child(quick_add),
        )
        .child(meta);
    if options.fixed_width || !options.fill {
        card = card.w(PRODUCT_CARD_W);
    }
    interactive(card)
}

/// Compact availability pill used by business cards and storefront headers.
/// `open` is the server-computed `isOpen` fact (or local merchant pause state).
pub fn availability_badge(key: String, open: bool, t: &Tokens) -> El {
    row()
        .key(key)
        .h(22.0)
        .px(8.0)
        .radius(11.0)
        .center_y()
        .gap(4.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            el()
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(if open { t.success } else { t.text_secondary }),
        )
        .child(
            text(if open { "Abierto" } else { "Cerrado" })
                .font(theme::CAPTION)
                .color(t.text),
        )
}

/// Shared business card for the home business strip.
pub fn business_card(
    s: &State,
    idx: usize,
    b: &crate::catalog::Business,
    km: f32,
    t: &Tokens,
) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let dist = if km.is_finite() {
        format!("{km:.1} km").replace('.', ",")
    } else {
        "Sin ubicación".to_string()
    };
    let meta = format!("{} min · {dist}", b.prep_minutes);
    let rating = {
        if b.rating_count == 0 {
            "Nuevo".to_string()
        } else {
            let star = format!("{:.1}", b.rating).replace('.', ",");
            format!("{star} ({})", b.rating_count)
        }
    };
    let address = if b.address.trim().is_empty() {
        b.city
    } else {
        b.address
    };
    let card_label = match b.availability_label() {
        Some(status) => format!(
            "Ver {} - {} - {status} - {rating} - {meta} - {address}",
            b.name, b.category
        ),
        None => format!(
            "Ver {} - {} - {rating} - {meta} - {address}",
            b.name, b.category
        ),
    };
    let mut photo_el = el()
        .key("business-photo")
        .w_full()
        .h(110.0)
        .child(image_el(photo.as_ref(), t))
        .child(photo_scrim(52.0, 58.0, t))
        .child(
            row()
                .key("biz-distance")
                .absolute(8.0, 8.0)
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(dist).font(theme::CAPTION).color(t.accent_text),
                ),
        );
    if let Some(open) = b.is_open {
        photo_el = photo_el.child(
            availability_badge(format!("business-status-{idx}"), open, t)
                .pin(None, Some(8.0), Some(8.0), None),
        );
    }

    interactive(
        col()
            .key(format!("business-{idx}"))
            .role("button")
            .label(card_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w(252.0)
            .radius(crate::ui::CARD_RADIUS)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.open_storefront(idx);
            })
            .child(photo_el)
            .child(
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(5.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .gap(6.0)
                            .child(
                                text(b.name)
                                    .font(theme::CARD_TITLE)
                                    .color(t.text)
                                    .truncate()
                                    .help_when_truncated(b.name),
                            )
                            .child(
                                row()
                                    .gap(3.0)
                                    .center_y()
                                    .child(icon(&crate::icons::STAR_ICON, 11.0).color(t.warning))
                                    .child(
                                        text(rating).font(theme::CAPTION).color(t.text_secondary),
                                    ),
                            ),
                    )
                    .child(
                        text(format!("{} · {meta}", b.category))
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate()
                            .help_when_truncated(format!("{} · {meta}", b.category)),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .gap(6.0)
                            .child(
                                text(address)
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .truncate()
                                    .help_when_truncated(address),
                            )
                            .child(icon(&crate::icons::ARROW_RIGHT_ICON, 14.0).color(t.text_secondary)),
                    ),
            ),
    )
}

/// Tiny helper so callers can reuse the image skeleton consistently.
pub fn cover_photo(image: Option<&rune::Image>, t: &Tokens) -> El {
    match image {
        Some(image) => el()
            .key("photo")
            .w_full()
            .h_full()
            .pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => el()
            .key("photo-skeleton")
            .w_full()
            .h_full()
            .fill(t.control_strong),
    }
}
