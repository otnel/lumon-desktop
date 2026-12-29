//! Shared marketplace cards/pieces used by Home, Explorar, Storefront and Deals.

use rune::{Align, Color, El, SurfaceFit, Tx, col, el, icon, row, spacer, text, text_input};

use crate::State;
use crate::catalog::Product;
use crate::home::{format_price, image_el};
use crate::icons::{
    CHEVRON_RIGHT_ICON, HEART_ICON, PLUS_ICON, SEARCH_ICON, SLIDERS_ICON, X_ICON,
};
use crate::notifications::{self, NoticeKind};
use crate::shop::CartItem;
use crate::theme::{self, Tokens};
use crate::toasts::{self, ToastKind};
use crate::view::interactive;

pub const PRODUCT_CARD_H: f32 = 228.0;
pub const PRODUCT_CARD_W: f32 = 212.0;
pub const PRODUCT_PHOTO_H: f32 = 124.0;

/// Replacing the fill keeps hover and press overlays from accumulating
/// on a selected filter. The border changes without moving the label.
fn filter_fills(t: &Tokens, selected: bool, idle: Color) -> [Color; 3] {
    if selected {
        [t.accent_soft, t.accent_soft, t.panel]
    } else {
        [idle, t.control, t.panel]
    }
}

pub(crate) fn filter_row(t: &Tokens, selected: bool, idle: Color) -> El {
    let [rest, hover, press] = filter_fills(t, selected, idle);
    row()
        .center_y()
        .fill(rest)
        .border(1.0, t.panel_border)
        .border_layout()
        .hover_fill(hover)
        .hover_border(t.text_secondary)
        .press_fill(press)
        .press_border(t.text)
}

/// Home and Explore share the query and keyboard behavior. Keep their
/// focus targets and scroll handling local to each surface.
pub(crate) fn catalog_search(
    s: &State,
    t: &Tokens,
    [field_key, input_key, clear_key]: [&'static str; 3],
    placeholder: &'static str,
    reset: fn(&mut State, &mut Tx),
) -> El {
    let mut field = row()
        .key(field_key)
        .grow(1.0)
        .min_w(0.0)
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .continuous_corners()
        .backdrop_blur(rune::BackdropBlur::new(10.0).saturate(1.2))
        .fill(if s.experimental_glass {
            t.control.alpha(0.84)
        } else {
            t.control
        })
        .border(1.0, if s.experimental_glass {
            t.control_border
        } else {
            t.panel_border
        })
        .border_layout()
        .focus_within_ring(2.0, 0.0, t.focus)
        .focus_within_ring_except(clear_key)
        .pl(7.0)
        .pr(4.0)
        .gap(9.0)
        .center_y()
        .child(
            el().size(26.0, 26.0)
                .shrink()
                .radius(9.0)
                .center()
                .fill(t.accent_soft)
                .border(1.0, t.accent_border.alpha(0.32))
                .border_layout()
                .child(icon(&SEARCH_ICON, 14.0).color(t.accent_text)),
        )
        .child(
            text_input(&s.search, theme::BODY)
                .key(input_key)
                .label("Buscar productos o negocios")
                .placeholder(placeholder, t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .h(32.0)
                .on_input_change(reset)
                .on_submit(move |state: &mut State, tx: &mut Tx| {
                    let query = state.search.text.trim().to_owned();
                    crate::palette::record_search(state, &query);
                    reset(state, tx);
                })
                .on_edit(|state: &mut State| &mut state.search),
        );
    if !s.search.text.is_empty() {
        field = field.child(interactive(
            el().key(clear_key)
                .role("button")
                .label("Limpiar búsqueda")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .size(32.0, 32.0)
                .radius(crate::ui::CONTROL_RADIUS)
                .center()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State, tx: &mut Tx| {
                    state.search.replace_text("");
                    reset(state, tx);
                    tx.focus(input_key, false);
                })
                .child(icon(&X_ICON, 14.0).color(t.text_secondary)),
        ));
    }
    field
}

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

pub(crate) fn options_label(p: &Product) -> Option<String> {
    match p.options.iter().map(|group| group.choices.len()).sum::<usize>() {
        0 => None,
        1 => Some("1 opción".to_owned()),
        n => Some(format!("{n} opciones")),
    }
}

pub(crate) fn product_caption(p: &Product, show_category: bool) -> String {
    let category = p.category.trim();
    let business = p.business.trim();
    if show_category
        && !category.is_empty()
        && !category.eq_ignore_ascii_case(p.name.trim())
        && !category.eq_ignore_ascii_case(business)
    {
        if business.is_empty() {
            return category.to_owned();
        }
        format!("{business} · {category}")
    } else {
        business.to_owned()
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
    let favorite = s.is_favorite(idx);
    let has_options = !p.options.is_empty();
    let option_label = options_label(p);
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
            .continuous_corners()
            .center()
            .backdrop_blur(rune::BackdropBlur::new(12.0).saturate(1.3))
            .fill(if s.experimental_glass {
                t.panel.alpha(0.74)
            } else {
                t.panel
            })
            .border(1.0, if favorite {
                t.accent_border
            } else {
                t.panel_border
            })
            .border_layout()
            .shadow(2.0, 6.0, theme::shadow(t).alpha(0.5))
            .hover(t.hover)
            .press(t.press)
            .press_scale(0.9)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if state.toggle_favorite(idx) {
                    toasts::push(state, tx, "Guardado en favoritos", ToastKind::Success);
                    notifications::push(
                        state,
                        tx,
                        "Guardado en favoritos",
                        format!("{fav_name} · {fav_business}"),
                        NoticeKind::Favorite,
                    );
                } else {
                    toasts::push(state, tx, "Quitado de favoritos", ToastKind::Info);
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
            .continuous_corners()
            .center()
            .fill(t.accent)
            .border(1.0, t.accent_hover)
            .border_layout()
            .shadow(3.0, 9.0, t.accent.alpha(if t.canvas.luminance() < 0.5 { 0.42 } else { 0.28 }))
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .press_scale(0.92)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if has_options {
                    state.open_product(idx);
                } else {
                    state.cart.push(CartItem {
                        product_idx: idx,
                        product_id: crate::catalog::remote_product(idx)
                            .map(|(id, _)| id)
                            .unwrap_or_default(),
                        qty: 1,
                        choices: Vec::new(),
                        unit_price: quick_price,
                    });
                    toasts::push(state, tx, "Agregado al carrito", ToastKind::Success);
                    crate::cloud::record_personalization_feedback(
                        state,
                        idx,
                        crate::personalization::InteractionKind::AddToCart,
                    );
                }
            })
            .child(
                icon(if has_options { &SLIDERS_ICON } else { &PLUS_ICON }, 15.0)
                    .color(t.on_accent),
            ),
    );

    let mut card_label = format!("{} — {} — {}", p.name, p.business, price);
    if let Some(label) = &option_label {
        card_label.push_str(&format!(" — {label}"));
    }

    let caption = if options.show_category {
        product_caption(p, true)
    } else if p.description.trim().is_empty() {
        p.category.clone()
    } else {
        p.description.split_whitespace().take(18).collect::<Vec<_>>().join(" ")
    };
    let mut meta = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(11.0)
        .pt(9.0)
        .gap(2.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.panel_border)
        .border_layout()
        .child(
            text(p.name.clone())
                .font(theme::CARD_TITLE)
                .color(t.text)
                .wrap()
                .max_lines(2)
                .help_when_truncated(p.name.clone()),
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
    if let Some(label) = option_label {
        price_row = price_row.child(
            text(label)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .shrink()
                .truncate(),
        );
    } else {
        price_row = price_row.child(
            el().size(22.0, 22.0)
                .shrink()
                .radius(7.0)
                .center()
                .fill(t.accent_soft)
                .border(1.0, t.accent_border.alpha(0.5))
                .border_layout()
                .child(icon(&CHEVRON_RIGHT_ICON, 12.0).color(t.accent_text)),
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
        .continuous_corners()
        .clip_rounded(crate::ui::CARD_RADIUS)
        .shadow(3.0, 12.0, theme::shadow(t))
        .hover_border(t.accent_border.alpha(0.7))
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
                .corners([crate::ui::CARD_RADIUS, crate::ui::CARD_RADIUS, 0.0, 0.0])
                .clip_rounded(crate::ui::CARD_RADIUS)
                .child(image_el(photo.as_ref(), t))
                .child(
                    el().inert()
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h(46.0)
                        .linear_gradient(
                            1.57,
                            [
                                (0.0, t.panel.alpha(0.34)),
                                (0.55, t.panel.alpha(0.10)),
                                (1.0, t.panel.alpha(0.0)),
                            ],
                        ),
                )
                .child(photo_scrim(PRODUCT_PHOTO_H - 64.0, 64.0, t))
                .child(heart)
                .child(crate::rune_fx::plastic(quick_add)),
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
        .continuous_corners()
        .backdrop_blur(rune::BackdropBlur::new(10.0).saturate(1.2))
        .fill(t.panel.alpha(0.82))
        .border(1.0, if open {
            t.success.alpha(0.55)
        } else {
            t.panel_border
        })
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
    let meta = format!("{} · {} min", b.category, b.prep_minutes);
    let rating = {
        if b.rating_count == 0 {
            "Nuevo".to_string()
        } else {
            let star = format!("{:.1}", b.rating).replace('.', ",");
            format!("{star} ({})", b.rating_count)
        }
    };
    let address = if b.address.trim().is_empty() {
        b.city.as_str()
    } else {
        b.address.as_str()
    };
    let card_label = match b.availability_label() {
        Some(status) => format!(
            "Ver {} — {status} — {rating} — {meta} · {dist} — {address}",
            b.name
        ),
        None => format!("Ver {} — {rating} — {meta} · {dist} — {address}", b.name),
    };
    let mut photo_el = el()
        .key("business-photo")
        .w_full()
        .h(110.0)
        .child(image_el(photo.as_ref(), t))
        .child(
            el().inert()
                .absolute(0.0, 0.0)
                .w_full()
                .h(42.0)
                .linear_gradient(
                    1.57,
                    [
                        (0.0, t.panel.alpha(0.32)),
                        (1.0, t.panel.alpha(0.0)),
                    ],
                ),
        )
        .child(photo_scrim(52.0, 58.0, t))
        .child(
            row()
                .key("biz-distance")
                .absolute(8.0, 8.0)
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .continuous_corners()
                .center_y()
                .backdrop_blur(rune::BackdropBlur::new(12.0).saturate(1.3))
                .fill(if s.experimental_glass {
                    t.panel.alpha(0.74)
                } else {
                    t.panel
                })
                .border(1.0, t.control_border.alpha(0.65))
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
            .continuous_corners()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(crate::ui::CARD_RADIUS)
            .shadow(3.0, 12.0, theme::shadow(t))
            .hover(t.hover)
            .hover_border(t.accent_border.alpha(0.7))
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
                                text(b.name.clone())
                                    .font(theme::CARD_TITLE)
                                    .color(t.text)
                                    .min_w(0.0)
                                    .shrink()
                                    .truncate()
                                    .help_when_truncated(b.name.clone()),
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
                        text(meta.clone())
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .truncate()
                            .help_when_truncated(meta),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .gap(6.0)
                            .child(
                                text(address.to_owned())
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .min_w(0.0)
                                    .shrink()
                                    .truncate()
                                    .help_when_truncated(address.to_owned()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeStyle;

    #[test]
    fn discovery_filter_labels_keep_contrast_in_all_interaction_states() {
        for style in [
            ThemeStyle::Mono,
            ThemeStyle::Color,
            ThemeStyle::Emerald,
            ThemeStyle::Sunset,
            ThemeStyle::Violet,
        ] {
            for dark in [true, false] {
                let t = theme::tokens(dark, style);
                for (base, idle) in [
                    (t.panel, t.control),
                    (t.panel, t.panel),
                    (t.control, t.panel),
                    (t.control, Color::TRANSPARENT),
                ] {
                    for selected in [true, false] {
                        let label = if selected { t.accent_text } else { t.text_secondary };
                        for fill in filter_fills(&t, selected, idle) {
                            // Rune colors store linear RGB with straight alpha.
                            let bg = fill.luminance() * fill.a + base.luminance() * (1.0 - fill.a);
                            let fg = label.luminance();
                            let ratio = (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05);
                            assert!(ratio >= 4.5, "{style:?}, dark={dark}, selected={selected}: {ratio}");
                        }
                    }
                }
            }
        }
    }
}
