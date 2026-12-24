//! Home ("Inicio") — role-specific landing content.
//!
//! Three profiles are kept separate and never share content:
//! - Cliente: discovery-first marketplace home. A compact hero banner, the
//!   global search capsule + location pill, a compact category rail, "Para ti"
//!   picks, "Vuelve a pedir", the distance-sorted business strip and a bounded
//!   product grid. Typing a query switches the panel into search mode: the
//!   editorial sections hide and a Results block (products ranked through
//!   `src/index.rs`, plus matching businesses only when there are any) renders
//!   right under the search row. Every section is bounded and hands off to
//!   Explorar or a storefront instead of growing with the catalog.
//! - Courier admin: operations monitoring landing.
//! - Negocio: merchant dashboard landing.
//!
//! Catalog data lives in `src/catalog.rs` (generated snapshot, images bundled);
//! search, distances and per-category/business buckets come from `src/index.rs`.

use rune::{
    Align, El, Icon, LoopSpec, ScrollSpec, SurfaceFit, col, el, icon, row, spacer, text, text_input,
};

use crate::catalog::{self, Business, Product};
use crate::icons::{
    ACTIVITY_ICON, ARROW_RIGHT_ICON, CHEVRON_DOWN_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON,
    HEART_ICON, MAP_PIN_ICON, PLUS_ICON, SEARCH_ICON, STAR_ICON, STORE_ICON, X_ICON,
};
use crate::index;
use crate::location;
use crate::notifications::{self, NoticeKind};
use crate::shop::CartItem;
use crate::theme::{self, Tokens};
use crate::toasts::{self, ToastKind};
use crate::view::{interactive, panel_shell};
use crate::{Role, State};

const PRODUCT_CARD_W: f32 = 212.0;
/// Minimum product card width for the adaptive (`auto_fit_columns`) grid.
const PRODUCT_CARD_MIN_W: f32 = 212.0;
const PRODUCT_PHOTO_H: f32 = 124.0;
const BUSINESS_PHOTO_H: f32 = 110.0;
/// Default home grid bound when no query or filter is active.
const HOME_PRODUCTS_DEFAULT: usize = 12;
/// Bound for search results and filtered product lists.
const HOME_PRODUCTS_FILTERED: usize = 24;

/// Role-specific home panel — Cliente, Courier admin and Negocio never share content.
pub fn home_panel(s: &State, t: &Tokens) -> El {
    match s.role {
        Role::Cliente => marketplace_home(s, t),
        Role::CourierAdmin => role_home(
            &ACTIVITY_ICON,
            "Monitoreo de couriers",
            "Sigue el estado de tu grupo de couriers, las entregas activas y las alertas del turno.",
            "El panel operativo se conecta al iniciar sesión.",
            t,
        ),
        Role::Negocio => role_home(
            &STORE_ICON,
            "Panel del negocio",
            "Ventas, pedidos, catálogo y clientes de tu negocio en un solo lugar.",
            "El panel del negocio se conecta al iniciar sesión.",
            t,
        ),
    }
}

fn marketplace_home(s: &State, t: &Tokens) -> El {
    let (searching, matched) = matching_products(s);
    let scroll = col()
        .key("home-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0);

    let content = if searching {
        // Search mode: the global query replaces the editorial sections and
        // results sit right under the search row. Matching businesses follow
        // the product results only when they exist (never an empty error).
        let mut results = scroll
            .child(top_row(s, t))
            .child(products_section(s, &matched, t));
        if let Some(block) = search_businesses(s, &matched, t) {
            results = results.child(block);
        }
        results
    } else {
        // Default discovery order: compact hero → search → categories →
        // bounded products (first full product card visible without scroll) →
        // businesses → picks → reorder → recent.
        scroll
            .child(hero(s, t))
            .child(top_row(s, t))
            .child(categories(s, t))
            .child(products_section(s, &matched, t))
            .child(businesses(s, t))
            .child(crate::deals::picks_section(s, t))
            .child(crate::deals::reorder_section(s, t))
            .child(crate::deals::recent_section(s, t))
    };

    panel_shell("panel-left", t).child(content)
}

fn role_home(glyph: &'static Icon, title: &str, body: &str, hint: &str, t: &Tokens) -> El {
    panel_shell("panel-left", t).child(
        col()
            .key("role-home")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .center()
            .gap(10.0)
            .child(icon(glyph, 36.0).color(t.accent))
            .child(
                text(title)
                    .font(theme::SECTION_TITLE)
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
            )
            .child(
                text(hint)
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .align(Align::Center),
            ),
    )
}

pub(crate) fn image_el(img: Option<&rune::Image>, t: &Tokens) -> El {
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
            .radius(0.0)
            .clip_rounded(0.0)
            .fill(t.control_strong)
            .child(
                el().key("photo-shimmer")
                    .absolute(0.0, 0.0)
                    .h_full()
                    .w(100.0)
                    .linear_gradient(
                        1.57,
                        [
                            (0.0, rune::Color::TRANSPARENT),
                            (0.5, t.hover),
                            (1.0, rune::Color::TRANSPARENT),
                        ],
                    )
                    .looping(LoopSpec {
                        delay: 0.0,
                        ..LoopSpec::slide(1.6, [-1.0, 0.0], [3.0, 0.0])
                    }),
            ),
    }
}

/// Real, catalog-backed promo badge with a Rune light sweep. There are no
/// fabricated discounts in the snapshot: "Combo" marks the catalogue combo
/// category and "Envío ₡0" is the app-wide zero-fee express delivery.
pub(crate) fn promo_label(product: &Product) -> &'static str {
    if product.category == "Combos" {
        "Combo"
    } else {
        "Envío ₡0"
    }
}

pub(crate) fn promo_badge(idx: usize, label: &str, t: &Tokens) -> El {
    let sheen = el()
        .key("promo-sheen")
        .inert()
        .absolute(0.0, 0.0)
        .h_full()
        .w(46.0)
        .linear_gradient(
            1.2,
            [
                (0.0, t.on_accent.alpha(0.0)),
                (0.5, t.on_accent.alpha(0.34)),
                (1.0, t.on_accent.alpha(0.0)),
            ],
        )
        .looping(LoopSpec {
            delay: 0.8,
            ..LoopSpec::slide(3.0, [-50.0, 0.0], [190.0, 0.0])
        });
    row()
        .key(format!("product-promo-{idx}"))
        .h(20.0)
        .px(7.0)
        .radius(6.0)
        .center_y()
        .clip_rounded(6.0)
        .linear_gradient(
            1.35,
            [(0.0, t.accent_hover), (1.0, t.accent)],
        )
        .border_linear_gradient(
            1.0,
            1.35,
            [
                (0.0, t.on_accent.alpha(0.35)),
                (1.0, t.on_accent.alpha(0.08)),
            ],
        )
        .child(sheen)
        .child(text(label).font(theme::SMALL_BOLD).color(t.on_accent))
}

/// Small tonal capsule that reports a real count next to a section title.
pub(crate) fn count_pill(label: String, t: &Tokens) -> El {
    row()
        .h(24.0)
        .px(10.0)
        .radius(12.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text_secondary))
}

/// Editorial section heading: accent rule + eyebrow + title.
pub(crate) fn section_heading(eyebrow: &str, title: &str, t: &Tokens) -> El {
    row()
        .center_y()
        .gap(10.0)
        .child(el().w(3.0).h(34.0).radius(1.5).fill(t.accent))
        .child(
            col()
                .gap(1.0)
                .child(text(eyebrow).font(theme::EYEBROW).color(t.accent_text))
                .child(text(title).font(theme::SECTION_TITLE).color(t.text)),
        )
}

/// Bottom scrim over a photo so overlay pills stay legible on bright shots.
fn photo_scrim(top: f32, height: f32, t: &Tokens) -> El {
    el().inert()
        .absolute(0.0, top)
        .w_full()
        .h(height)
        .linear_gradient(
            0.0,
            [
                (0.0, t.panel.alpha(0.55)),
                (0.55, t.panel.alpha(0.22)),
                (1.0, t.panel.alpha(0.0)),
            ],
        )
}

/// Top scrim over the hero photo so the counter and arrows stay legible on bright shots.
fn photo_top_scrim(height: f32, t: &Tokens) -> El {
    el().inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h(height)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, t.panel.alpha(0.55)),
                (0.55, t.panel.alpha(0.22)),
                (1.0, t.panel.alpha(0.0)),
            ],
        )
}

/// Hero slide count for the compact home banner.
const HERO_SLIDES: usize = 3;
/// Compact hero height: an editorial banner, not a full landing block.
const HERO_H: f32 = 144.0;
/// Visible gap between hero dot pills.
const HERO_DOT_GAP: f32 = 5.5;
/// Padding around each dot pill that turns it into a >=24x28 hit target. The
/// dots row overlaps these targets so the visible gap above stays unchanged.
const HERO_DOT_HIT_PAD: f32 = 8.5;
/// Overlay card width on the hero photo seam.
const HERO_OVERLAY_W: f32 = 172.0;

/// Hero carousel slide: a real catalog subject (featured product, top
/// category or nearest business) with its own copy, photo, overlay card and
/// primary call to action.
struct HeroSlide {
    eyebrow: &'static str,
    title: String,
    caption: String,
    cta_label: String,
    card_tag: &'static str,
    card_title: String,
    card_meta: String,
    card_price: String,
    slide_idx: usize,
}

fn hero_slides(s: &State) -> [HeroSlide; HERO_SLIDES] {
    let listed = product_categories();
    let (cat_name, cat_count, cat_first) = listed
        .first()
        .cloned()
        .unwrap_or_else(|| ("Categorías".to_string(), 0, 0));

    let nearest = (0..catalog::businesses().len()).min_by(|&a, &b| {
        index::business_distance(location::user_point(s), a).total_cmp(&index::business_distance(location::user_point(s), b))
    });

    let (featured_idx, featured) = catalog::products()
        .iter()
        .enumerate()
        .find(|(_, p)| !p.options.is_empty())
        .unwrap_or((0, &catalog::products()[0]));
    let featured_options: usize = featured.options.iter().map(|g| g.choices.len()).sum();

    let (biz_idx, biz, biz_meta) = match nearest {
        Some(idx) => {
            let b = &catalog::businesses()[idx];
            let km = index::business_distance(location::user_point(s), idx);
            let dist = if km.is_finite() {
                format!("{km:.1} km").replace('.', ",")
            } else {
                "sin ubicación".to_string()
            };
            (idx, b, format!("{} min · {dist}", b.prep_minutes))
        }
        None => (0, &catalog::businesses()[0], String::from("cerca de ti")),
    };

    [
        HeroSlide {
            eyebrow: "LUMON · LIMÓN",
            title: "Lo bueno, a la vuelta.".to_string(),
            caption: format!(
                "{} productos · {} categorías · {} negocios.",
                catalog::products().len(),
                listed.len(),
                catalog::businesses().len()
            ),
            cta_label: format!("Ver {}", featured.name),
            card_tag: "DESTACADO",
            card_title: featured.name.to_string(),
            card_meta: format!("{featured_options} opciones"),
            card_price: format_price(featured.price),
            slide_idx: featured_idx,
        },
        HeroSlide {
            eyebrow: "CATEGORÍA TOP",
            title: "Lo tuyo, recién hecho.".to_string(),
            caption: format!("{cat_name} · {cat_count} productos listos para pedir."),
            cta_label: format!("Ver {cat_name}"),
            card_tag: "CATEGORÍA",
            card_title: cat_name.clone(),
            card_meta: product_count_label(cat_count),
            card_price: String::new(),
            slide_idx: cat_first,
        },
        HeroSlide {
            eyebrow: "NEGOCIO CERCA",
            title: "Tu próxima parada.".to_string(),
            caption: format!("{} · {} · {}", biz.name, biz.category, biz_meta),
            cta_label: format!("Ver {}", biz.name),
            card_tag: "NEGOCIO",
            card_title: biz.name.to_string(),
            card_meta: biz_meta,
            card_price: format_rating(biz.rating, biz.rating_count),
            slide_idx: biz_idx,
        },
    ]
}

fn hero_slide_photo<'a>(s: &'a State, slide: usize, slide_idx: usize) -> Option<&'a rune::Image> {
    let photos = s.photos.as_ref()?;
    match slide {
        0 => Some(photos.hero()),
        1 => photos.product(slide_idx),
        _ => photos.business(slide_idx),
    }
}

fn hero_arrow(
    key: &'static str,
    label: &'static str,
    glyph: &'static Icon,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        el().key(key)
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .size(26.0, 26.0)
            .radius(13.0)
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(on_press)
            .child(icon(glyph, 13.0).color(t.text)),
    )
}

/// Compact editorial hero banner: headline + optional photo pane, accent wash,
/// soft accent glow, slowly turning conic light, top hairline, a single
/// primary CTA and slide controls (arrows + dots). Keeps the carousel keys.
fn hero(s: &State, t: &Tokens) -> El {
    let slides = hero_slides(s);
    let active = s.hero_slide % HERO_SLIDES;
    let slide = &slides[active];
    let slide_idx = slide.slide_idx;

    let glow = el()
        .key("hero-glow")
        .inert()
        .absolute(-40.0, -160.0)
        .size(460.0, 460.0)
        .radius(230.0)
        .radial_gradient(
            [0.42, 0.5],
            230.0,
            [
                (0.0, t.accent.alpha(0.16)),
                (0.5, t.accent.alpha(0.05)),
                (1.0, t.accent.alpha(0.0)),
            ],
        );

    let hairline = el()
        .key("hero-hairline")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h(2.0)
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [
                (0.0, t.accent.alpha(0.0)),
                (0.35, t.accent.alpha(0.45)),
                (0.5, t.accent.alpha(0.95)),
                (0.65, t.accent.alpha(0.45)),
                (1.0, t.accent.alpha(0.0)),
            ],
        );

    let sheen = el()
        .key("hero-sheen")
        .inert()
        .absolute(-0.06, -0.4)
        .size(260.0, 260.0)
        .radius(130.0)
        .conic_gradient(
            [0.5, 0.5],
            0.0,
            [
                (0.0, t.accent.alpha(0.0)),
                (0.22, t.accent.alpha(0.18)),
                (0.42, t.accent.alpha(0.0)),
                (0.75, t.accent.alpha(0.10)),
                (1.0, t.accent.alpha(0.0)),
            ],
        )
        .looping(LoopSpec::conic_angle(12.0));

    let wash = el()
        .key("hero-wash")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            2.35,
            [(0.0, t.accent.alpha(0.18)), (0.45, t.panel), (1.0, t.panel)],
        );

    let cta = interactive(
        row()
            .key("hero-cta")
            .role("button")
            .label(slide.cta_label.clone())
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .shrink()
            .min_w(0.0)
            .h(40.0)
            .px(14.0)
            .gap(6.0)
            .radius(14.0)
            .center_y()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(move |state: &mut State| match active {
                0 => state.open_product(slide_idx),
                1 => {
                    state.category = 1;
                    state.business_filter = None;
                    state.search.replace_text("");
                }
                _ => {
                    state.open_storefront(slide_idx);
                    state.business_filter = None;
                    state.category = 0;
                    state.search.replace_text("");
                }
            })
            .child(
                text(slide.cta_label.clone())
                    .font(theme::BUTTON)
                    .color(t.on_accent)
                    .truncate()
                    .help_when_truncated(slide.cta_label.clone()),
            )
            .child(icon(&ARROW_RIGHT_ICON, 14.0).color(t.on_accent)),
    );

    let secondary = interactive(
        row()
            .key("hero-secondary")
            .role("button")
            .label("Explorar todo el catálogo")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(40.0)
            .px(14.0)
            .radius(14.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.control)
            .border_layout()
            .hover_fill(t.control_strong)
            .hover_border(t.control_strong)
            .press_fill(t.press)
            .on_press(|state: &mut State| state.go_to(1))
            .child(text("Explorar todo").font(theme::BUTTON).color(t.text)),
    );

    // A collapsed chat restores full width, so the photo pane returns; with
    // the split chat open the hero swaps to a compact, untruncated variant.
    let compact = s.active_order.is_some() && !s.chat_collapsed;
    let title_el = if compact {
        text(slide.title.clone())
            .font(theme::PRODUCT_TITLE)
            .color(t.text)
            .wrap()
            .max_lines(2)
            .help_when_truncated(slide.title.clone())
    } else {
        text(slide.title.clone())
            .font(theme::DISPLAY)
            .color(t.text)
            .truncate()
            .help_when_truncated(slide.title.clone())
    };
    let mut copy = col()
        .key("hero-copy")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .pl(20.0)
        .pr(if compact { 104.0 } else { 20.0 })
        .py(6.0)
        .gap(2.0)
        .justify_center()
        .child(
            row().center_y().gap(4.0).child(
                row()
                    .h(20.0)
                    .px(8.0)
                    .radius(10.0)
                    .gap(4.0)
                    .center_y()
                    .fill(t.accent_soft)
                    .child(el().key("dot").size(6.0, 6.0).radius(3.0).fill(t.accent))
                    .child(
                        text(slide.eyebrow)
                            .font(theme::EYEBROW)
                            .color(t.accent_text),
                    ),
            ),
        )
        .child(title_el);
    if !compact {
        copy = copy.child(
            text(slide.caption.clone())
                .font(theme::BODY)
                .color(t.text_secondary)
                .max_w(420.0)
                .truncate()
                .help_when_truncated(slide.caption.clone()),
        );
    }
    let mut cta_row = row().gap(8.0).center_y().pt(4.0).child(cta);
    if !compact {
        cta_row = cta_row.child(secondary);
    }
    copy = copy.child(cta_row);

    let card = interactive(
        col()
            .key("hero-featured")
            .role("button")
            .label(format!("{} — {}", slide.card_title, slide.card_meta))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .absolute(-64.0, 24.0)
            .w(HERO_OVERLAY_W)
            .padding(10.0)
            .gap(2.0)
            .radius(14.0)
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_border(t.accent)
            .press(t.press)
            .child(
                text(slide.card_tag)
                    .font(theme::EYEBROW)
                    .color(t.accent_text),
            )
            .child(
                text(slide.card_title.clone())
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .wrap()
                    .max_lines(2)
                    .help_when_truncated(slide.card_title.clone()),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        text(slide.card_price.clone())
                            .font(theme::PRICE)
                            .color(t.text),
                    )
                    .child(
                        text(slide.card_meta.clone())
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    ),
            ),
    )
    .on_press(move |state: &mut State| match active {
        0 => state.open_product(slide_idx),
        1 => {
            state.category = 1;
            state.business_filter = None;
            state.search.replace_text("");
        }
        _ => {
            state.open_storefront(slide_idx);
            state.business_filter = None;
            state.category = 0;
            state.search.replace_text("");
        }
    });

    let mut dots = row().center_y().gap(HERO_DOT_GAP - HERO_DOT_HIT_PAD * 2.0);
    for i in 0..HERO_SLIDES {
        let on = i == active;
        let pill_w = if on { 18.0 } else { 7.0 };
        let hit_w = pill_w + HERO_DOT_HIT_PAD * 2.0;
        dots = dots.child(interactive(
            el().key(format!("hero-dot-{i}"))
                .role("button")
                .label(format!("Diapositiva {} de {}", i + 1, HERO_SLIDES))
                .help(format!("Ir a la diapositiva {} de {}", i + 1, HERO_SLIDES))
                .checked(on)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .size(hit_w, 28.0)
                .radius(12.0)
                .center()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.hero_slide = i)
                .child(el().size(pill_w, 7.0).radius(3.5).fill(if on {
                    t.accent
                } else {
                    t.text_secondary
                })),
        ));
    }

    let controls = col()
        .key("hero-controls")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(8.0)
        .justify_between()
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(6.0)
                .child(
                    row()
                        .h(26.0)
                        .px(8.0)
                        .radius(13.0)
                        .center_y()
                        .fill(t.panel)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .role("status")
                        .label(format!("Diapositiva {} de {}", active + 1, HERO_SLIDES))
                        .child(
                            text(format!("{} / {}", active + 1, HERO_SLIDES))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                )
                .child(hero_arrow(
                    "hero-prev",
                    "Diapositiva anterior",
                    &CHEVRON_LEFT_ICON,
                    t,
                    |state: &mut State| {
                        state.hero_slide = (state.hero_slide + HERO_SLIDES - 1) % HERO_SLIDES;
                    },
                ))
                .child(hero_arrow(
                    "hero-next",
                    "Siguiente diapositiva",
                    &CHEVRON_RIGHT_ICON,
                    t,
                    |state: &mut State| {
                        state.hero_slide = (state.hero_slide + 1) % HERO_SLIDES;
                    },
                )),
        )
        .child(row().w_full().justify_end().child(dots));

    // With the temporary chat panel open the home panel is half width: drop
    // the photo pane and keep copy + controls legible instead of cramped.
    let mut hero = row()
        .key("home-hero")
        .w_full()
        .h(HERO_H)
        .radius(18.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(18.0)
        .on_key(
            |state: &mut State, ev: &rune::KeyEvent, _tx: &mut rune::Tx| match ev.key {
                rune::Key::Left => {
                    state.hero_slide = (state.hero_slide + HERO_SLIDES - 1) % HERO_SLIDES;
                    true
                }
                rune::Key::Right => {
                    state.hero_slide = (state.hero_slide + 1) % HERO_SLIDES;
                    true
                }
                _ => false,
            },
        )
        .child(wash)
        .child(glow)
        .child(sheen)
        .child(hairline);
    hero = if compact {
        hero.child(copy).child(controls)
    } else {
        hero.child(copy).child(
            el().key("hero-photo")
                .w_frac(0.38)
                .h_full()
                .child(image_el(hero_slide_photo(s, active, slide.slide_idx), t))
                .child(photo_top_scrim(64.0, t))
                .child(photo_scrim(HERO_H - 48.0, 48.0, t))
                .child(card)
                .child(controls),
        )
    };
    hero
}

fn top_row(s: &State, t: &Tokens) -> El {
    let location_label = location::user_label(s);
    let mut search = row()
        .key("home-search")
        .grow(1.0)
        .min_w(180.0)
        .h(46.0)
        .radius(23.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.accent)
        .focus_within_ring_except("search-clear")
        .px(15.0)
        .gap(10.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 17.0).color(t.text_secondary))
        .child(
            text_input(&s.search, theme::BODY)
                .key("home-search-input")
                .label("Buscar productos o negocios")
                .placeholder("Busca productos o negocios…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.search)
                .on_submit(|state: &mut State, _tx: &mut rune::Tx| {
                    let typed = state.search.text.trim().to_string();
                    crate::palette::record_search(state, &typed);
                }),
        );
    if !s.search.text.trim().is_empty() {
        search = search.child(interactive(
            el().key("search-clear")
                .role("button")
                .label("Limpiar búsqueda")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .size(26.0, 26.0)
                .radius(13.0)
                .center()
                .fill(t.control_strong)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| state.search.replace_text(""))
                .child(icon(&X_ICON, 13.0).color(t.text_secondary)),
        ));
    }

    let location_pill = interactive(
        row()
            .key("home-location")
            .role("button")
            .label(format!("Cambiar ubicación, actual: {}", location_label))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(46.0)
            .px(12.0)
            .gap(8.0)
            .radius(23.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| location::open_modal(state))
            .child(
                el().size(30.0, 30.0)
                    .radius(15.0)
                    .fill(t.accent_soft)
                    .center()
                    .child(icon(&MAP_PIN_ICON, 15.0).color(t.accent_text)),
            )
            .child(
                col()
                    .gap(0.0)
                    .child(
                        text("Ubicación")
                            .font(theme::CHIP_SUB)
                            .color(t.text_secondary),
                    )
                    .child(text(location_label).font(theme::CHIP_TITLE).color(t.text)),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 14.0).color(t.text_secondary)),
    );

    row()
        .key("home-top")
        .w_full()
        .gap(10.0)
        .center_y()
        .child(search)
        .child(location_pill)
}

/// Categories derived from the real catalog: only categories that actually have
/// products are shown (zero-product sectors stay hidden). Ordered by product count.
pub(crate) fn product_categories() -> Vec<(String, usize, usize)> {
    index::categories()
        .iter()
        .map(|category| (category.name.to_string(), category.count, category.first_idx))
        .collect()
}

fn selected_category(s: &State) -> Option<String> {
    if s.category == 0 {
        None
    } else {
        product_categories()
            .get(s.category - 1)
            .map(|(name, _, _)| name.clone())
    }
}

fn categories(s: &State, t: &Tokens) -> El {
    let listed = product_categories();
    let all_active = s.category == 0;

    let all_pill = interactive(
        row()
            .key("cat-all")
            .role("button")
            .label("Todas las categorías")
            .checked(all_active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(40.0)
            .px(14.0)
            .gap(6.0)
            .radius(20.0)
            .center_y()
            .fill(if all_active { t.accent } else { t.control })
            .border(1.0, if all_active { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if all_active {
                t.accent_hover
            } else {
                t.control_strong
            })
            .hover_border(if all_active { t.accent_hover } else { t.accent })
            .press_fill(if all_active { t.accent_press } else { t.press })
            .press_border(if all_active { t.accent_press } else { t.accent })
            .hover_group()
            .on_press(|state: &mut State| {
                state.category = 0;
                state.business_filter = None;
            })
            .child(
                icon(&PLUS_ICON, 13.0)
                    .color(if all_active {
                        t.on_accent
                    } else {
                        t.text_secondary
                    })
                    .group_color(if all_active { t.on_accent } else { t.text }),
            )
            .child(text("Todas").font(theme::TAB_LABEL).color(if all_active {
                t.on_accent
            } else {
                t.text
            })),
    );

    let hint = match listed.len() {
        1 => "1 categoría".to_string(),
        n => format!("{n} categorías"),
    };
    let header = row()
        .key("category-header")
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(section_heading("EXPLORA", "Categorías", t))
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(count_pill(hint, t))
                .child(see_all_action(
                    "categories-see-all",
                    "Ver todas",
                    t,
                    |state: &mut State| {
                        state.go_to(1);
                    },
                )),
        );

    let mut strip = row()
        .key("categories")
        .w_full()
        .scroll_x()
        .scroll_edge_fade(16.0)
        .gap(8.0)
        .child(all_pill);
    for (idx, (name, count, first_idx)) in listed.iter().enumerate() {
        let selected = s.category == idx + 1;
        let fg = if selected { t.on_accent } else { t.text };
        let thumb = image_el(s.photos.as_ref().and_then(|p| p.product(*first_idx)), t);
        let count_label = match count {
            1 => "1 producto".to_string(),
            n => format!("{n} productos"),
        };
        let aria = format!("{name}, {count_label}");
        strip = strip.child(interactive(
            row()
                .key(format!("cat-{}", idx + 1))
                .role("button")
                .label(aria)
                .checked(selected)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(40.0)
                .pl(5.0)
                .pr(13.0)
                .gap(8.0)
                .radius(20.0)
                .center_y()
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
                .hover_border(if selected { t.accent_hover } else { t.accent })
                .press_fill(if selected { t.accent_press } else { t.press })
                .press_border(if selected { t.accent_press } else { t.accent })
                .hover_group()
                .on_press(move |state: &mut State| {
                    state.category = idx + 1;
                    state.business_filter = None;
                })
                .child(
                    el().key("thumb")
                        .size(30.0, 30.0)
                        .radius(15.0)
                        .clip_rounded(15.0)
                        .fill(t.control_strong)
                        .border(
                            1.0,
                            if selected {
                                t.on_accent.alpha(0.45)
                            } else {
                                t.panel_border
                            },
                        )
                        .border_layout()
                        .child(thumb),
                )
                .child(text(name.clone()).font(theme::TAB_LABEL).color(fg))
                .child(
                    text(count.to_string())
                        .font(theme::CHIP_SUB)
                        .color(if selected {
                            t.on_accent.alpha(0.78)
                        } else {
                            t.text_secondary
                        })
                        .group_color(if selected {
                            t.on_accent.alpha(0.78)
                        } else {
                            t.text
                        }),
                ),
        ));
    }

    col()
        .key("category-section")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(strip)
}

/// "1 producto" / "N productos".
fn product_count_label(count: usize) -> String {
    match count {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    }
}

/// "1 negocio" / "N negocios".
fn business_count_label(count: usize) -> String {
    match count {
        1 => "1 negocio".to_string(),
        n => format!("{n} negocios"),
    }
}

/// Tonal "Ver todos" text/arrow action closing a bounded section.
fn see_all_action(
    key: &'static str,
    label: &'static str,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .shrink()
            .h(28.0)
            .px(10.0)
            .gap(4.0)
            .radius(14.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(t.text))
            .child(icon(&ARROW_RIGHT_ICON, 13.0).color(t.text_secondary)),
    )
}

/// Removable active-filter chip shown in the products header.
fn filter_chip(
    key: &'static str,
    label: String,
    aria: String,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(aria)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .shrink()
            .h(26.0)
            .px(10.0)
            .gap(6.0)
            .radius(13.0)
            .center_y()
            .fill(t.accent_soft)
            .hover(t.hover)
            .press(t.press)
            .on_press(on_press)
            .child(
                text(label.clone())
                    .font(theme::CHIP_SUB)
                    .color(t.accent_text)
                    .truncate()
                    .help_when_truncated(label),
            ),
    )
}

/// Coarse relevance tier matching `index::search_products` ranking so equal
/// ranks can be tie-broken by distance from the selected zone.
fn search_tier(product: &Product, folded_query: &str) -> u8 {
    let name = index::fold(product.name);
    if name == folded_query {
        0
    } else if name.starts_with(folded_query) {
        1
    } else if name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .any(|word| word.starts_with(folded_query))
    {
        2
    } else if name.contains(folded_query) {
        3
    } else if index::fold(product.category).contains(folded_query) {
        4
    } else if index::fold(product.business).contains(folded_query) {
        5
    } else if index::fold(product.sector).contains(folded_query) {
        6
    } else {
        7
    }
}

/// Products matching the home search query and active filters, already ordered
/// for `s.sort`: search relevance (ties broken by distance), price ascending or
/// price descending. With an empty query the list stays in catalog order.
fn matching_products(s: &State) -> (bool, Vec<usize>) {
    let raw = s.search.text.trim();
    let searching = !raw.is_empty();
    let category = selected_category(s);
    let business_name = s
        .business_filter
        .and_then(|idx| catalog::businesses().get(idx))
        .map(|b| b.name);
    let passes = |idx: usize| -> bool {
        let Some(product) = catalog::products().get(idx) else {
            return false;
        };
        if s.only_favorites && !s.favorites.contains(&idx) {
            return false;
        }
        if category
            .as_deref()
            .is_some_and(|name| product.category != name)
        {
            return false;
        }
        if business_name.is_some_and(|name| product.business != name) {
            return false;
        }
        true
    };

    let mut hits: Vec<usize> = if searching {
        index::search_products(raw)
            .into_iter()
            .filter(|&idx| passes(idx))
            .collect()
    } else {
        (0..catalog::products().len())
            .filter(|&idx| passes(idx))
            .collect()
    };

    match s.sort {
        1 => hits.sort_by(|&a, &b| catalog::products()[a].price.cmp(&catalog::products()[b].price)),
        2 => hits.sort_by(|&a, &b| catalog::products()[b].price.cmp(&catalog::products()[a].price)),
        _ if searching => {
            let folded = index::fold(raw);
            hits.sort_by(|&a, &b| {
                let tier_a = search_tier(&catalog::products()[a], &folded);
                let tier_b = search_tier(&catalog::products()[b], &folded);
                tier_a
                    .cmp(&tier_b)
                    .then_with(|| {
                        index::product_distance(location::user_point(s), a)
                            .total_cmp(&index::product_distance(location::user_point(s), b))
                    })
                    .then_with(|| a.cmp(&b))
            });
        }
        _ => {}
    }
    (searching, hits)
}

/// Bounded product section shared by the default home and search mode: true
/// total in the count pill, adaptive card grid and a "Ver todos en Explorar"
/// hand-off that keeps the active query and filters.
fn products_section(s: &State, visible: &[usize], t: &Tokens) -> El {
    let searching = !s.search.text.trim().is_empty();
    let category = selected_category(s);
    let business_filter = s
        .business_filter
        .and_then(|idx| catalog::businesses().get(idx).map(|b| b.name));
    let filters_active = s.category != 0 || s.business_filter.is_some() || s.only_favorites;
    let limit = if searching || filters_active {
        HOME_PRODUCTS_FILTERED
    } else {
        HOME_PRODUCTS_DEFAULT
    };
    let total = visible.len();
    let count = if searching || filters_active {
        format!("{total} de {} productos", catalog::products().len())
    } else {
        product_count_label(total)
    };

    let (eyebrow, title) = if searching {
        ("EXPLORA", "Resultados")
    } else {
        ("CERCA DE TI", "Productos")
    };

    let mut meta = row()
        .key("products-meta")
        .center_y()
        .flex_wrap()
        .min_w(0.0)
        .gap(8.0);
    if let Some(name) = business_filter {
        meta = meta.child(filter_chip(
            "clear-business-filter",
            format!("Solo {name}"),
            format!("Solo {name}, quitar filtro"),
            t,
            |state: &mut State| state.business_filter = None,
        ));
    }
    if searching {
        if let Some(name) = category {
            meta = meta.child(filter_chip(
                "clear-category-filter",
                format!("Categoría: {name}"),
                format!("Categoría {name}, quitar filtro"),
                t,
                |state: &mut State| state.category = 0,
            ));
        }
    }
    meta = meta.child(count_pill(count, t));
    if total > 0 {
        meta = meta.child(see_all_action(
            "products-see-all",
            "Ver todos en Explorar",
            t,
            |state: &mut State| state.go_to(1),
        ));
    }

    let header = col()
        .key("products-header")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .key("products-title-row")
                .w_full()
                .center_y()
                .justify_between()
                .flex_wrap()
                .gap(8.0)
                .child(section_heading(eyebrow, title, t))
                .child(meta),
        )
        .child(sort_controls(s, t));

    let body = if total == 0 {
        products_empty(searching, t)
    } else {
        // Equal adaptive columns: `auto_fill_columns` keeps every card at one
        // column width when a filter narrows the grid to one or two products
        // (auto-fit would stretch a lone card across the whole panel).
        let mut grid = el()
            .key("product-grid")
            .w_full()
            .auto_fill_columns(PRODUCT_CARD_MIN_W)
            .gap(10.0);
        for &idx in visible.iter().take(limit) {
            if let Some(product) = catalog::products().get(idx) {
                grid = grid.child(product_card_grid(s, idx, product, t));
            }
        }
        grid
    };

    col()
        .key("products")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(body)
}

/// Favorites toggle + sort pills in the products header.
fn sort_controls(s: &State, t: &Tokens) -> El {
    let fav_active = s.only_favorites;
    let fav_toggle = interactive(
        row()
            .key("products-fav-filter")
            .role("button")
            .label("Solo favoritos")
            .checked(fav_active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(28.0)
            .px(10.0)
            .gap(5.0)
            .radius(14.0)
            .center_y()
            .fill(if fav_active { t.accent } else { t.control })
            .border(1.0, if fav_active { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if fav_active {
                t.accent_hover
            } else {
                t.control_strong
            })
            .on_press(|state: &mut State| state.only_favorites = !state.only_favorites)
            .child(icon(&HEART_ICON, 12.0).color(if fav_active {
                t.on_accent
            } else {
                t.text_secondary
            }))
            .child(
                text("Favoritos")
                    .font(theme::TAB_LABEL)
                    .color(if fav_active {
                        t.on_accent
                    } else {
                        t.text_secondary
                    }),
            ),
    );

    let mut sort_pills = row()
        .key("products-sort")
        .center_y()
        .flex_wrap()
        .gap(6.0)
        .child(fav_toggle);
    for (idx, label) in ["Relevancia", "Precio ↑", "Precio ↓"].iter().enumerate() {
        let active = s.sort == idx;
        sort_pills = sort_pills.child(interactive(
            row()
                .key(format!("sort-{idx}"))
                .role("button")
                .label(*label)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(28.0)
                .px(12.0)
                .radius(14.0)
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
                .press_fill(if active { t.accent_press } else { t.press })
                .hover_border(if active { t.accent_hover } else { t.accent })
                .press_border(if active { t.accent_press } else { t.accent })
                .hover_group()
                .on_press(move |state: &mut State| state.sort = idx)
                .child(
                    text(*label)
                        .font(theme::TAB_LABEL)
                        .color(if active {
                            t.on_accent
                        } else {
                            t.text_secondary
                        })
                        .group_color(if active { t.on_accent } else { t.text }),
                ),
        ));
    }
    sort_pills
}

fn products_empty(searching: bool, t: &Tokens) -> El {
    let (title, hint) = if searching {
        (
            "Sin resultados",
            "Prueba con otro término o limpia los filtros.",
        )
    } else {
        (
            "Sin productos con estos filtros",
            "Prueba con otra categoría, negocio o término de búsqueda.",
        )
    };
    col()
        .key("products-empty")
        .role("status")
        .label(format!("{title}. {hint}"))
        .w_full()
        .py(20.0)
        .center()
        .gap(8.0)
        .child(text(title).font(theme::PANEL_TITLE).color(t.text))
        .child(
            text(hint)
                .font(theme::BODY)
                .color(t.text_secondary)
                .align(Align::Center),
        )
        .child(interactive(
            row()
                .key("clear-filters")
                .role("button")
                .label("Limpiar filtros")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(34.0)
                .px(14.0)
                .gap(6.0)
                .radius(17.0)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| {
                    state.search.replace_text("");
                    state.category = 0;
                    state.business_filter = None;
                    state.sort = 0;
                    state.only_favorites = false;
                })
                .child(icon(&X_ICON, 12.0).color(t.accent_text))
                .child(
                    text("Limpiar filtros")
                        .font(theme::TAB_LABEL)
                        .color(t.accent_text),
                ),
        ))
}

/// Fixed-width product card used by the Favoritos grid.
fn product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    product_card_inner(s, idx, p, t, false)
}

/// Stretching product card for the adaptive home/search grid.
fn product_card_grid(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    product_card_inner(s, idx, p, t, true)
}

fn product_card_inner(s: &State, idx: usize, p: &Product, t: &Tokens, fill: bool) -> El {
    let price = format_price(p.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let favorite = s.favorites.contains(&idx);
    let quick_price = p.price;
    let has_options = !p.options.is_empty();
    let option_count: usize = p.options.iter().map(|g| g.choices.len()).sum();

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
            .focus_ring(2.0, 2.0, t.accent)
            .hover_alone()
            .pin(None, Some(8.0), Some(8.0), None)
            .size(26.0, 26.0)
            .radius(13.0)
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .press_scale(0.9)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                if let Some(pos) = state.favorites.iter().position(|f| *f == idx) {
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
            .child(icon(&HEART_ICON, 13.0).color(if favorite {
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
            .focus_ring(2.0, 2.0, t.accent)
            .hover_alone()
            .pin(None, None, Some(8.0), Some(8.0))
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(t.accent)
            .border(1.5, t.on_accent.alpha(0.6))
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

    let mut card_label = format!("{} — {} — {} — {}", p.name, p.business, price, p.category);
    if has_options {
        card_label.push_str(&format!(" — {option_count} opciones"));
    }
    let mut card = col()
        .key(format!("product-{idx}"))
        .role("button")
        .label(card_label)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.accent)
        .min_w(0.0)
        .h(256.0)
        .radius(14.0)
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
            el().key("product-photo")
                .w_full()
                .h(PRODUCT_PHOTO_H)
                .corners([14.0, 14.0, 0.0, 0.0])
                .clip_rounded(14.0)
                .child(image_el(photo, t))
                .child(photo_scrim(PRODUCT_PHOTO_H - 64.0, 64.0, t))
                .child(promo_badge(idx, promo_label(p), t).absolute(8.0, 8.0))
                .child(if has_options {
                    row()
                        .key("product-options-pill")
                        .absolute(8.0, 32.0)
                        .h(20.0)
                        .px(7.0)
                        .radius(10.0)
                        .center_y()
                        .fill(t.panel)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(format!("{option_count} opciones"))
                                .font(theme::CHIP_SUB)
                                .color(t.accent_text),
                        )
                } else {
                    el().key("product-options-pill").hidden(true)
                })
                .child(heart)
                .child(quick_add),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(10.0)
                .gap(2.0)
                .child(
                    text(p.category)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate()
                        .help_when_truncated(p.category),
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
                    text(p.business)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate()
                        .help_when_truncated(p.business),
                )
                .child(spacer())
                .child(
                    row().w_full().center_y().justify_between()
                        .child(
                            text(price.clone())
                                .font(theme::PRICE)
                                .color(t.text),
                        ),
                ),
        );
    if !fill {
        card = card.w(PRODUCT_CARD_W);
    }
    interactive(card)
}

/// Distance-sorted business strip for the default home (query empty). Cards
/// open the business storefront (`business_view`) instead of filtering.
fn businesses(s: &State, t: &Tokens) -> El {
    let category = selected_category(s);
    let mut visible: Vec<(usize, &Business, f32)> = catalog::businesses()
        .iter()
        .enumerate()
        .filter(|(idx, _)| {
            category.as_deref().is_none_or(|name| {
                index::business_products(*idx)
                    .iter()
                    .any(|&p| catalog::products()[p].category == name)
            })
        })
        .map(|(idx, b)| (idx, b, index::business_distance(location::user_point(s), idx)))
        .collect();
    visible.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));

    let count = business_count_label(visible.len());
    let body = if visible.is_empty() {
        empty_state(
            "Sin negocios en esta categoría",
            "Prueba con otra categoría o término de búsqueda.",
            t,
        )
    } else {
        business_strip(s, visible, t)
    };

    col()
        .key("businesses")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .key("section-businesses")
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(section_heading("DESCUBRE", "Negocios cerca de ti", t))
                .child(row().center_y().gap(8.0).child(count_pill(count, t)).child(
                    see_all_action("businesses-see-all", "Ver todos", t, |state: &mut State| {
                        state.go_to(1)
                    }),
                )),
        )
        .child(body)
}

/// Matching businesses for search mode; `None` when nothing matches so the
/// panel never renders an empty businesses error ahead of or after results.
fn search_businesses(s: &State, matched_products: &[usize], t: &Tokens) -> Option<El> {
    let raw = s.search.text.trim();
    let folded = index::fold(raw);
    if folded.is_empty() {
        return None;
    }
    let category = selected_category(s);
    let mut visible: Vec<(usize, &Business, f32)> = catalog::businesses()
        .iter()
        .enumerate()
        .filter(|(idx, b)| {
            if s.business_filter.is_some_and(|filtered| filtered != *idx) {
                return false;
            }
            let products = index::business_products(*idx);
            if let Some(name) = category.as_deref() {
                if !products
                    .iter()
                    .any(|&p| catalog::products()[p].category == name)
                {
                    return false;
                }
            }
            if s.only_favorites && !products.iter().any(|p| s.favorites.contains(p)) {
                return false;
            }
            let text_hit =
                index::fold(b.name).contains(&folded) || index::fold(b.category).contains(&folded);
            let product_hit = products.iter().any(|p| matched_products.contains(p));
            text_hit || product_hit
        })
        .map(|(idx, b)| (idx, b, index::business_distance(location::user_point(s), idx)))
        .collect();
    if visible.is_empty() {
        return None;
    }
    visible.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    let count = business_count_label(visible.len());
    Some(
        col()
            .key("businesses")
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .key("section-businesses")
                    .w_full()
                    .center_y()
                    .justify_between()
                    .gap(8.0)
                    .child(section_heading("DESCUBRE", "Negocios", t))
                    .child(count_pill(count, t)),
            )
            .child(business_strip(s, visible, t)),
    )
}

fn business_strip(s: &State, visible: Vec<(usize, &Business, f32)>, t: &Tokens) -> El {
    let mut grid = row().key("business-grid").w_full().scroll_x().gap(10.0);
    for (idx, business, km) in visible.into_iter().take(12) {
        grid = grid.child(business_card(s, idx, business, km, t));
    }
    grid
}

fn business_card(s: &State, idx: usize, b: &Business, km: f32, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let dist = if km.is_finite() {
        format!("{km:.1} km").replace('.', ",")
    } else {
        "Sin ubicación".to_string()
    };
    let meta = format!("{} min · {dist}", b.prep_minutes);
    let rating = format_rating(b.rating, b.rating_count);
    let product_label = product_count_label(index::business_products(idx).len());
    let address = if b.address.trim().is_empty() {
        b.city
    } else {
        b.address
    };
    let card_label = format!(
        "Ver {} — {} — {rating} — {product_label} — {meta} — {address} — {dist}",
        b.name, b.category
    );

    let photo_el = el()
        .key("business-photo")
        .w_full()
        .h(BUSINESS_PHOTO_H)
        .child(image_el(photo, t))
        .child(photo_scrim(BUSINESS_PHOTO_H - 58.0, 58.0, t))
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
                .child(text(dist).font(theme::CHIP_SUB).color(t.accent_text)),
        )
        .child(
            row()
                .key("biz-product-count")
                .absolute(8.0, BUSINESS_PHOTO_H - 8.0 - 22.0)
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(product_label)
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );

    interactive(
        col()
            .key(format!("business-{idx}"))
            .role("button")
            .label(card_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .w(252.0)
            .radius(14.0)
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .hover_border(t.accent.alpha(0.5))
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.open_storefront(idx);
            })
            .child(photo_el)
            .child(
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(6.0)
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
                                    .child(icon(&STAR_ICON, 11.0).color(t.warning))
                                    .child(
                                        text(rating).font(theme::CHIP_SUB).color(t.text_secondary),
                                    ),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                text(b.category)
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .truncate()
                                    .help_when_truncated(b.category),
                            )
                            .child(
                                text(meta.clone())
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .truncate()
                                    .help_when_truncated(meta),
                            ),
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
                            .child(icon(&ARROW_RIGHT_ICON, 14.0).color(t.accent_text)),
                    ),
            ),
    )
}

/// Favoritos panel (Cliente): products hearted from the product window.
pub fn favorites_panel(s: &State, t: &Tokens) -> El {
    let favs: Vec<(usize, &Product)> = s
        .favorites
        .iter()
        .filter_map(|idx| catalog::products().get(*idx).map(|p| (*idx, p)))
        .collect();
    let count = match favs.len() {
        1 => "1 favorito".to_string(),
        n => format!("{n} favoritos"),
    };
    let mut list = col()
        .key("favorites-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(12.0)
        .child(
            row()
                .key("favorites-head")
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(icon(&HEART_ICON, 18.0).color(t.danger))
                        .child(text("Favoritos").font(theme::SECTION_TITLE).color(t.text)),
                )
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(text(count).font(theme::CAPTION).color(t.text_secondary))
                        .child(if favs.is_empty() {
                            el().key("favorites-clear").hidden(true)
                        } else {
                            interactive(
                                row()
                                    .key("favorites-clear")
                                    .role("button")
                                    .label("Vaciar favoritos")
                                    .focusable(true)
                                    .press_on_return()
                                    .focus_ring(2.0, 2.0, t.accent)
                                    .h(28.0)
                                    .px(12.0)
                                    .radius(14.0)
                                    .center_y()
                                    .fill(t.control)
                                    .border(1.0, t.panel_border)
                                    .border_layout()
                                    .hover(t.hover)
                                    .hover_fill(t.control_strong)
                                    .press(t.press)
                                    .on_press(|state: &mut State, tx: &mut rune::Tx| {
                                        state.favorites.clear();
                                        toasts::push(
                                            state,
                                            tx,
                                            "Favoritos vaciados",
                                            ToastKind::Info,
                                        );
                                    })
                                    .child(
                                        text("Limpiar")
                                            .font(theme::TAB_LABEL)
                                            .color(t.text_secondary),
                                    ),
                            )
                        }),
                ),
        );
    if favs.is_empty() {
        list = list.child(
            col()
                .key("favorites-empty")
                .role("status")
                .label("Sin favoritos todavía. Toca el corazón en la ventana de un producto para guardarlo aquí.")
                .w_full()
                .py(28.0)
                .center()
                .gap(8.0)
                .radius(14.0)
                .clip_rounded(14.0)
                .radial_gradient(
                    [0.5, 0.0],
                    320.0,
                    [
                        (0.0, t.accent.alpha(0.05)),
                        (1.0, t.accent.alpha(0.0)),
                    ],
                )
                .child(
                    icon(&HEART_ICON, 34.0)
                        .color(t.text_secondary)
                        .a11y_hidden(),
                )
                .child(
                    text("Sin favoritos todavía")
                        .font(theme::PANEL_TITLE)
                        .color(t.text),
                )
                .child(
                    text("Toca el corazón en la ventana de un producto para guardarlo aquí.")
                        .font(theme::BODY)
                        .color(t.text_secondary)
                        .align(Align::Center),
                )
                .child(
                    interactive(
                        row().key("favorites-empty-action")
                            .role("button")
                            .label("Explorar el catálogo")
                            .focusable(true)
                            .press_on_return()
                            .focus_ring(2.0, 2.0, t.accent)
                            .h(34.0)
                            .px(16.0)
                            .radius(17.0)
                            .center_y()
                            .fill(t.accent_soft)
                            .hover(t.hover)
                            .hover_fill(t.control_strong)
                            .press(t.press)
                            .on_press(|state: &mut State| state.go_to(1))
                            .child(
                                text("Explorar el catálogo")
                                    .font(theme::TAB_LABEL)
                                    .color(t.accent_text),
                            ),
                    ),
                ),
        );
    } else {
        let mut grid = row().key("favorites-grid").w_full().flex_wrap().gap(10.0);
        for (idx, product) in favs {
            grid = grid.child(product_card(s, idx, product, t));
        }
        list = list.child(grid);
    }
    panel_shell("panel-left", t).child(list)
}

fn empty_state(title: &str, body: &str, t: &Tokens) -> El {
    col()
        .key("empty-state")
        .role("status")
        .label(format!("{title}. {body}"))
        .w_full()
        .py(20.0)
        .center()
        .gap(6.0)
        .child(text(title).font(theme::PANEL_TITLE).color(t.text))
        .child(
            text(body)
                .font(theme::BODY)
                .color(t.text_secondary)
                .align(Align::Center),
        )
        .child(interactive(
            row()
                .key("businesses-clear-filters")
                .role("button")
                .label("Limpiar filtros")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(34.0)
                .px(14.0)
                .gap(6.0)
                .radius(17.0)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| {
                    state.search.replace_text("");
                    state.category = 0;
                    state.business_filter = None;
                    state.sort = 0;
                    state.only_favorites = false;
                })
                .child(icon(&X_ICON, 12.0).color(t.accent_text))
                .child(
                    text("Limpiar filtros")
                        .font(theme::TAB_LABEL)
                        .color(t.accent_text),
                ),
        ))
}

/// CRC has no cents in this catalog: `price` stores whole colones.
pub(crate) fn format_price(price: i64) -> String {
    let digits = price.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("₡{out}")
}

fn format_rating(avg: f32, count: u32) -> String {
    if count == 0 {
        "Nuevo".to_string()
    } else {
        let star = format!("{avg:.1}").replace('.', ",");
        match count {
            1 => format!("{star} (1)"),
            n => format!("{star} ({n})"),
        }
    }
}
