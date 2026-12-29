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
//! Catalog data comes from the live LUMON API catalog (cached on disk by
//! `src/catalog_cache.rs`); search, distances and per-category/business buckets
//! come from `src/index.rs`.


use rune::{
    Align, El, Icon, LineCap, LoopSpec, Path, ScrollSpec, Shape, SurfaceFit, Tx, canvas, col,
    el, icon, row, text,
};

use crate::catalog::{self, Business, Product};
use crate::explore::{self, DiscoveryView, Matches, PAGE_SIZE};
use crate::icons::{
    ACTIVITY_ICON, ARROW_RIGHT_ICON, CHEVRON_DOWN_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON,
    HEART_ICON, MAP_PIN_ICON, STORE_ICON, X_ICON,
};
use crate::index;
use crate::location;
use crate::marketplace_ui;
use crate::rune_fx::{self, AuroraSpec};
use crate::theme::{self, Tokens};
use crate::toasts::{self, ToastKind};
use crate::view::{interactive, panel_shell};
use crate::{Role, State};

/// Default home grid bound when no query or filter is active.
const HOME_PRODUCTS_DEFAULT: usize = 12;
/// Bound for search results and filtered product lists.
const HOME_PRODUCTS_FILTERED: usize = 24;

/// Role-specific home panel — Cliente, Courier admin and Negocio never share content.
pub fn home_panel(s: &State, t: &Tokens, width: f32) -> El {
    match s.role {
        Role::Cliente => marketplace_home(s, t, width),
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

fn marketplace_home(s: &State, t: &Tokens, width: f32) -> El {
    if catalog::products().is_empty() || catalog::businesses().is_empty() {
        return panel_shell("panel-left", t).child(catalog_wait_panel(s, t));
    }
    let searching = !s.search.text.trim().is_empty();
    let matched = s.results.products(s);
    let scroll = col()
        .key("home-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .on_scroll_tail_gap_if(160.0, |state: &mut State, far| {
            if !far {
                crate::cloud::request_next_catalog_page(state);
            }
            false
        })
        .gap(24.0);

    let content = if searching {
        // Search mode: the global query replaces the editorial sections and
        // results sit right under the search row. Matching businesses follow
        // the product results only when they exist (never an empty error).
        let mut results = scroll
            .child(top_row(s, t))
            .child(products_section(s, &matched, t));
        if let Some(block) = search_businesses(s, &matched.visible, t) {
            results = results.child(block);
        }
        if s.cloud.catalog_search_active.as_deref() == Some(s.search.text.trim())
            && (s.cloud.catalog_search_cursor.is_some() || s.cloud.catalog_search_loading)
        {
            results = results.child(search_results_footer(
                s,
                matched.visible.len(),
                t,
            ));
        }
        results.child(crate::cloud::discovery_footer(s, t))
    } else {
        // Default discovery order: search → compact hero → categories →
        // bounded products (first full product card visible without scroll) →
        // businesses → picks → reorder → recent.
        let mut discovery = scroll.child(top_row(s, t)).child(hero(s, t, width));
        if !s.cloud.discovery.offers.is_empty() {
            discovery = discovery.child(crate::deals::offer_section(s, t, None));
        }
        if matched.category_total() > 0 {
            discovery = discovery.child(categories(s, &matched, t));
        }
        discovery
            .child(products_section(s, &matched, t))
            .child(businesses(s, t))
            .child(crate::deals::picks_section(s, t))
            .child(crate::deals::reorder_section(s, t))
            .child(crate::deals::recent_section(s, t))
    };

    panel_shell("panel-left", t).child(content)
}

/// Layered glass medallion used by empty/waiting/role panels.
fn status_medallion(glyph: &'static Icon, ink: rune::Color, t: &Tokens) -> El {
    el().size(72.0, 72.0)
        .radius(22.0)
        .continuous_corners()
        .center()
        .radial_gradient(
            [0.5, 0.38],
            56.0,
            [
                (0.0, t.accent_soft),
                (0.60, t.panel_alt),
                (1.0, t.control),
            ],
        )
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(4.0, 12.0, theme::shadow(t))
        .child(
            el().size(46.0, 46.0)
                .radius(15.0)
                .continuous_corners()
                .center()
                .fill(t.panel.alpha(0.55))
                .border(1.0, t.accent_border.alpha(0.5))
                .border_layout()
                .shadow(1.0, 4.0, theme::shadow(t).alpha(0.5))
                .child(icon(glyph, 24.0).color(ink)),
        )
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
            .child(status_medallion(glyph, t.accent_text, t))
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
                row()
                    .center_y()
                    .gap(6.0)
                    .child(el().size(5.0, 5.0).radius(2.5).fill(t.accent_indicator))
                    .child(
                        text(hint)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .align(Align::Center),
                    ),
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
            .linear_gradient(
                1.57,
                [
                    (0.0, t.control_strong),
                    (0.5, t.panel_alt),
                    (1.0, t.control_strong),
                ],
            ),
    }
}

/// Shown by Cliente marketplace surfaces while the live LUMON catalog is
/// downloading or when it could not be reached.
pub(crate) fn catalog_wait_panel(s: &State, t: &Tokens) -> El {
    let loading = !s.cloud.enabled || s.cloud.catalog_loading;
    let mut block = col()
        .key("catalog-loading")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .center()
        .gap(10.0)
        .child(status_medallion(
            &STORE_ICON,
            if loading { t.accent_text } else { t.danger },
            t,
        ))
        .child(
            text(if loading {
                "Cargando el catálogo de LUMON…"
            } else {
                "No pudimos cargar el catálogo"
            })
            .font(theme::SECTION_TITLE)
            .color(t.text)
            .align(Align::Center),
        );
    if loading {
        let mut dots = row().key("catalog-loading-dots").gap(5.0).center_y();
        for (i, low) in [0.30f32, 0.45, 0.60].into_iter().enumerate() {
            let dot = el().size(6.0, 6.0).radius(3.0).fill(t.accent_indicator);
            dots = dots.child(if s.reduce_motion {
                dot
            } else {
                dot.looping(LoopSpec::opacity(1.4, i as f64 * 0.18, low, 0.95))
            });
        }
        block = block.child(dots);
    }
    block = block.child(
        text(if loading {
            "Descargando negocios y productos desde LUMON."
        } else {
            "Revisa tu conexión e intenta de nuevo."
        })
        .font(theme::BODY)
        .color(t.text_secondary)
        .max_w(360.0)
        .wrap()
        .align(Align::Center),
    );
    if !loading {
        block = block.child(crate::ui::button(
            "catalog-retry",
            "Reintentar",
            None,
            crate::ui::ButtonTone::Primary,
            crate::ui::ButtonSize::Regular,
            None,
            t,
            |state| crate::cloud::retry_live_catalog(state),
        ));
    }
    block
}

/// Quiet count caption next to a section title.
pub(crate) fn count_pill(label: String, t: &Tokens) -> El {
    crate::ui::count_text(label, t)
}

/// Editorial section title with the shared accent marker and optional eyebrow.
pub(crate) fn section_heading(eyebrow: &str, title: &str, t: &Tokens) -> El {
    let marker = el()
        .w(3.0)
        .h(18.0)
        .radius(1.5)
        .shrink()
        .fill(t.accent_indicator);
    let title_row = row()
        .center_y()
        .gap(9.0)
        .child(marker)
        .child(text(title).font(theme::SECTION_TITLE).color(t.text));
    if eyebrow.is_empty() {
        row()
            .key("section-heading")
            .center_y()
            .child(title_row)
    } else {
        col()
            .key("section-heading")
            .gap(2.0)
            .child(
                row()
                    .center_y()
                    .gap(6.0)
                    .child(el().size(4.0, 4.0).radius(2.0).fill(t.accent_indicator))
                    .child(
                        text(eyebrow)
                            .font(theme::EYEBROW)
                            .color(t.text_secondary),
                    ),
            )
            .child(title_row)
    }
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
pub(crate) const HERO_SLIDES: usize = 3;
/// Compact hero height: an editorial banner, not a full landing block.
const HERO_H: f32 = 144.0;
/// Fixed hit areas keep pointer and keyboard targets still as slides change.
const HERO_DOT_TARGET: f32 = 28.0;
/// Editorial slides are snapshots of actual catalog subjects. No coupon,
/// discount, rating or open status is inferred from the order of results.
pub(crate) struct HeroSlide {
    title: String,
    caption: String,
    action: &'static str,
    fact: String,
    slide_idx: usize,
}

fn hero_slides(s: &State) -> [HeroSlide; HERO_SLIDES] {
    let businesses = catalog::businesses();
    let products = catalog::products();
    let origin = location::user_point(s);
    // Resolve a single storefront in one pass. Prefer an open or unconfirmed
    // store, then finite distance, with catalog order breaking ties.
    let biz_idx = (0..businesses.len())
        .min_by(|&a, &b| {
            let rank = |i: usize| match businesses[i].is_open {
                Some(true) => 0,
                None => 1,
                Some(false) => 2,
            };
            rank(a).cmp(&rank(b)).then_with(|| {
                index::business_distance(origin, a).total_cmp(&index::business_distance(origin, b))
            })
        })
        .unwrap_or_default();
    let biz = &businesses[biz_idx];
    let km = index::business_distance(origin, biz_idx);
    let mut business_info = biz.category.to_string();
    if let Some(status) = biz.availability_label() {
        business_info.push_str(&format!(" · {status}"));
    }
    if km.is_finite() {
        business_info.push_str(&format!(" · {km:.1} km").replace('.', ","));
    }

    // Consider a bounded sample from the featured shop and the first page.
    // Check catalog metadata without decoding pictures we won't display.
    let related = index::business_products(biz_idx);
    let featured_idx = related.iter().copied().take(12)
        .chain(0..products.len().min(24))
        .find(|&i| catalog::product_image_url(i).is_some())
        .unwrap_or_else(|| related.first().copied().unwrap_or(0));
    let featured = &products[featured_idx];
    let mut product_info = featured.business.to_string();
    if let Some(options) = marketplace_ui::options_label(featured) {
        product_info.push_str(&format!(" · {options}"));
    }

    let category_slide = match index::categories().first() {
        Some(top) => HeroSlide {
            title: top.name.to_string(),
            caption: "Explora la categoría".to_owned(),
            action: "Ver categoría",
            fact: product_count_label(top.count),
            slide_idx: index::category_products(1)
                .iter()
                .copied()
                .take(12)
                .find(|&i| catalog::product_image_url(i).is_some())
                .unwrap_or(top.first_idx),
        },
        None => HeroSlide {
            title: "Explora el catálogo".to_owned(),
            caption: business_count_label(businesses.len()),
            action: "Ver catálogo",
            fact: product_count_label(products.len()),
            slide_idx: featured_idx,
        },
    };

    [
        HeroSlide {
            title: featured.name.to_string(),
            caption: product_info,
            action: "Ver producto",
            fact: format_price(featured.price),
            slide_idx: featured_idx,
        },
        category_slide,
        HeroSlide {
            title: biz.name.to_string(),
            caption: business_info,
            action: "Ver negocio",
            fact: if biz.rating_count > 0 {
                format_rating(biz.rating, biz.rating_count)
            } else {
                format!("{} min", biz.prep_minutes)
            },
            slide_idx: biz_idx,
        },
    ]
}

fn hero_slide_photo(s: &State, slide: usize, slide_idx: usize) -> Option<rune::Image> {
    let photos = s.photos.as_ref()?;
    if slide == 2 {
        photos.business_large(slide_idx)
    } else {
        photos.product_large(slide_idx)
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
            .focus_ring(2.0, 2.0, t.focus)
            .size(34.0, 34.0)
            .radius(17.0)
            .continuous_corners()
            .center()
            .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.35))
            .fill(t.panel.alpha(0.62))
            .border(1.0, t.control_border.alpha(0.45))
            .border_layout()
            .shadow(2.0, 7.0, theme::shadow(t).alpha(0.5))
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(on_press)
            .child(icon(glyph, 13.0).color(t.text)),
    )
}

/// Category shortcuts change only one filter. Keep the business, distance,
/// price and favorites that determined the number on the shortcut.
fn select_category(state: &mut State, category: usize) {
    if state.category != category {
        state.category = category;
        state.explore_limit = PAGE_SIZE;
    }
}

fn show_results(state: &mut State) {
    state.disclosure.narrow_filters = false;
    state.go_to(1);
}

/// The hero offers the full catalog. “Ver todos” keeps the current filters.
fn open_full_catalog(state: &mut State) {
    if explore::has_product_filters(state) {
        explore::reset_product_filters(state);
    } else {
        state.explore_biz_query.replace_text("");
    }
    show_results(state);
}

/// The seam card and the main button always open the same catalog item.
fn open_slide(state: &mut State, active: usize, idx: usize) {
    match active {
        0 => state.open_product(idx),
        1 if !index::categories().is_empty() => {
            // The featured category describes the full catalog.
            explore::reset_product_filters(state);
            select_category(state, 1);
            state.search.replace_text("");
        }
        1 => open_full_catalog(state),
        _ => state.open_storefront(idx),
    }
}

fn hero(s: &State, t: &Tokens, width: f32) -> El {
    let slides = s.results.hero.get(s, || hero_slides(s));
    let active = s.hero_slide % HERO_SLIDES;
    let slide = &slides[active];
    let slide_idx = slide.slide_idx;
    let compact = s.active_order.is_some() && !s.chat_collapsed;
    let wide = !compact && width >= 900.0;
    let height = if wide { 184.0 } else { HERO_H };
    let action_label = format!("{} · {} · {}", slide.action, slide.title, slide.fact);

    let cta = interactive(
        row()
            .key("hero-cta")
            .role("button")
            .label(action_label.clone())
            .help(action_label.clone())
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .shrink()
            .min_w(0.0)
            .h(40.0)
            .px(14.0)
            .gap(6.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(move |state: &mut State| open_slide(state, active, slide_idx))
            .child(text(slide.action).font(theme::BUTTON).color(t.on_accent))
            .child(icon(&ARROW_RIGHT_ICON, 14.0).color(t.on_accent)),
    );
    let cta = if s.experimental_metal {
        rune_fx::metal_frame(cta, crate::ui::CONTROL_RADIUS, false, t, !s.reduce_motion)
    } else {
        cta
    };

    let secondary = interactive(
        row()
            .key("hero-secondary")
            .role("button")
            .label("Explorar todo el catálogo")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(40.0)
            .px(14.0)
            .radius(10.0)
            .continuous_corners()
            .center_y()
            .backdrop_blur(rune::BackdropBlur::new(14.0).saturate(1.3))
            .fill(if s.experimental_glass {
                t.panel.alpha(0.54)
            } else {
                t.panel.alpha(0.82)
            })
            .border(1.0, if s.experimental_glass {
                t.control_border.alpha(0.8)
            } else {
                t.panel_border
            })
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(open_full_catalog)
            .child(text("Explorar").font(theme::BUTTON).color(t.text))
            .child(icon(&CHEVRON_RIGHT_ICON, 13.0).color(t.text_secondary)),
    );

    let title_el = text(slide.title.clone())
        .key("hero-title")
        .font(if wide { theme::DISPLAY } else { theme::PRODUCT_TITLE })
        .color(t.text)
        .w_full()
        .wrap()
        .max_lines(2)
        .help_when_truncated(slide.title.clone());
    let supporting = if compact { &slide.fact } else { &slide.caption };
    let mut copy = col()
        .key("hero-copy")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .pl(if wide { 24.0 } else { 16.0 })
        .pr(if compact { 104.0 } else { 16.0 })
        .gap(if wide { 6.0 } else { 3.0 })
        .justify_center();
    if !compact {
        copy = copy.child(
            row()
                .key("hero-eyebrow")
                .self_start()
                .shrink()
                .h(26.0)
                .px(10.0)
                .gap(6.0)
                .radius(13.0)
                .continuous_corners()
                .center_y()
                .backdrop_blur(rune::BackdropBlur::new(14.0).saturate(1.3))
                .fill(t.accent_soft)
                .border(1.0, t.accent_border.alpha(0.42))
                .border_layout()
                .shadow(1.0, 4.0, theme::shadow(t).alpha(0.45))
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(t.accent_indicator)
                        .shadow(0.0, 4.0, t.accent.alpha(0.5)),
                )
                .child(
                    text("Selección del barrio")
                        .font(theme::CAPTION)
                        .color(t.accent_text),
                ),
        );
    }
    copy = copy
        .child(title_el)
        .child(
            text(supporting.clone())
                .key("hero-caption")
                .font(theme::BODY)
                .color(t.text_secondary)
                .w_full()
                .truncate()
                .help_when_truncated(supporting.clone()),
        );
    let mut cta_row = row().gap(8.0).center_y().pt(4.0).child(cta);
    if !compact && (active != 1 || !index::categories().is_empty()) {
        cta_row = cta_row.child(secondary);
    }
    copy = copy.child(cta_row);

    // Keep the fact on its own opaque surface. The price stays readable
    // regardless of the exposure or composition of a merchant's photo.
    let card = interactive(
        row()
            .key("hero-featured")
            .role("button")
            .label(action_label)
            .help(slide.fact.clone())
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .absolute(12.0, height - 56.0)
            .max_w((width * 0.44 - 120.0).max(100.0))
            .h(44.0)
            .px(12.0)
            .center_y()
            .radius(crate::ui::CONTROL_RADIUS)
            .continuous_corners()
            .backdrop_blur(rune::BackdropBlur::new(14.0).saturate(1.4).contrast(1.02))
            .fill(t.panel.alpha(0.82))
            .border(1.0, t.accent_border)
            .border_layout()
            .shadow(4.0, 12.0, theme::shadow(t))
            .hover_fill(t.control_strong)
            .press_fill(t.press)
            .child(
                el().size(7.0, 7.0)
                    .radius(3.5)
                    .shrink()
                    .fill(t.accent_indicator)
                    .shadow(0.0, 5.0, t.accent.alpha(0.55)),
            )
            .child(
                text(slide.fact.clone())
                    .font(if wide && active == 0 { theme::PRICE_LG } else { theme::PRICE })
                    .color(t.text)
                    .min_w(0.0)
                    .truncate(),
            ),
    )
    .on_press(move |state: &mut State| open_slide(state, active, slide_idx));

    let mut dots = row()
        .key("hero-pages")
        .center_y()
        .radius(14.0)
        .backdrop_blur(rune::BackdropBlur::new(12.0).saturate(1.35))
        .fill(if s.experimental_glass {
            t.panel.alpha(0.74)
        } else {
            t.panel
        })
        .border(1.0, t.panel_border)
        .border_layout();
    for i in 0..HERO_SLIDES {
        let on = i == active;
        let pill_w = if on { 18.0 } else { 7.0 };
        dots = dots.child(interactive(
            el().key(format!("hero-dot-{i}"))
                .role("button")
                .label(format!("Diapositiva {} de {}", i + 1, HERO_SLIDES))
                .help(format!("Ir a la diapositiva {} de {}", i + 1, HERO_SLIDES))
                .checked(on)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, -2.0, t.focus)
                .size(HERO_DOT_TARGET, HERO_DOT_TARGET)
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
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .gap(8.0)
                .child(
                    row()
                        .key("hero-counter")
                        .shrink()
                        .h(26.0)
                        .px(9.0)
                        .gap(4.0)
                        .radius(13.0)
                        .center_y()
                        .backdrop_blur(rune::BackdropBlur::new(12.0).saturate(1.3))
                        .fill(t.panel.alpha(0.70))
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(format!("{:02}", active + 1))
                                .font(theme::CHIP_SUB)
                                .color(t.accent_text),
                        )
                        .child(
                            text(format!("/ {:02}", HERO_SLIDES))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                )
                .child(dots),
        );

    // With the temporary chat panel open the home panel is half width: drop
    // the photo pane and keep copy + controls legible instead of cramped.
    let mut hero = row()
        .key("home-hero")
        .w_full()
        .h(height)
        .radius(22.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(22.0)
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
        .continuous_corners();
    let dark_surface = t.canvas.luminance() < 0.5;
    let boost = if s.experimental_wow { 1.25 } else { 1.0 };
    hero = hero.child(if s.experimental_aurora {
        rune_fx::aurora(
            AuroraSpec::new(
                [
                    t.hero_to,
                    t.hero_from,
                    rune_fx::aurora_hue(t, s.theme_style),
                    t.panel,
                ],
                (if dark_surface { 0.70 } else { 0.50 }) * boost,
                !s.reduce_motion,
            )
            .speed(if s.experimental_wow { 0.24 } else { 0.18 })
            .seed(1.7),
        )
        .key("hero-aurora")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
    } else {
        el().key("hero-aurora")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .linear_gradient(
                std::f32::consts::FRAC_PI_2,
                [(0.0, t.hero_from), (1.0, t.hero_to)],
            )
    });
    hero = hero.child(
        el().key("hero-wash")
            .inert()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .linear_gradient(
                std::f32::consts::FRAC_PI_2,
                [
                    (
                        0.0,
                        t.panel.alpha(if dark_surface { 0.56 } else { 0.82 }),
                    ),
                    (
                        0.52,
                        t.panel.alpha(if dark_surface { 0.26 } else { 0.48 }),
                    ),
                    (1.0, t.panel.alpha(0.0)),
                ],
            ),
    );
    // Faint topographic contours run under the copy and fade into the photo
    // edge: a quiet Rune vector signature shared with the theme preview.
    let contour_alpha = if dark_surface { 0.16 } else { 0.11 };
    let contours = canvas(
        Shape::new()
            .stroke_path(
                &Path::from_svg("M 0 122 C 86 58 152 154 228 96 C 300 40 368 96 438 66"),
                1.3,
                LineCap::Round,
                t.accent_text.alpha(contour_alpha),
            )
            .stroke_path(
                &Path::from_svg("M 0 144 C 92 96 156 176 232 118 C 304 62 372 116 438 88"),
                1.0,
                LineCap::Round,
                t.accent_text.alpha(contour_alpha * 0.55),
            )
            .stroke_path(
                &Path::from_svg("M 0 98 C 80 32 142 130 214 72 C 286 14 356 70 438 40"),
                1.0,
                LineCap::Round,
                t.accent_text.alpha(contour_alpha * 0.65),
            ),
    )
    .key("hero-contours")
    .inert()
    .absolute(204.0, 8.0)
    .size(438.0, 168.0);
    hero = hero.child(contours);
    // Sparse glints drifting across the aurora side; held still with Reduce Motion.
    let glints = [
        ("hero-glint-0", 318.0, 26.0, 4.0, 7.5, 0.4, 0.30),
        ("hero-glint-1", 466.0, 112.0, 3.0, 9.0, 1.7, 0.55),
        ("hero-glint-2", 286.0, 128.0, 2.5, 8.2, 3.1, 0.42),
        ("hero-glint-3", 512.0, 34.0, 2.5, 10.0, 2.2, 0.62),
    ];
    for (key, x, y, size, period, delay, low) in glints {
        let glint = el()
            .key(key)
            .inert()
            .absolute(x, y)
            .size(size, size)
            .radius(size * 0.5)
            .fill(t.accent_text.alpha(0.80))
            .shadow(0.0, 4.0, t.accent.alpha(0.55));
        hero = hero.child(if s.reduce_motion {
            glint
        } else {
            glint.looping(LoopSpec::opacity(period, delay, low, 0.95))
        });
    }
    hero = if compact {
        hero.child(copy).child(controls)
    } else {
        hero.child(copy).child(
            el().key("hero-photo")
                .w_frac(if wide { 0.50 } else { 0.44 })
                .h_full()
                .child(image_el(hero_slide_photo(s, active, slide.slide_idx).as_ref(), t))
                .child(
                    el().inert()
                        .absolute(0.0, 0.0)
                        .w(54.0)
                        .h_full()
                        .linear_gradient(
                            0.0,
                            [
                                (0.0, t.panel.alpha(0.82)),
                                (0.45, t.panel.alpha(0.34)),
                                (1.0, t.panel.alpha(0.0)),
                            ],
                        ),
                )
                .child(
                    el().inert()
                        .absolute(0.0, 0.0)
                        .w(1.0)
                        .h_full()
                        .fill(t.accent_border.alpha(0.35)),
                )
                .child(photo_top_scrim(64.0, t))
                .child(photo_scrim(height - 48.0, 48.0, t))
                .child(card)
                .child(controls),
        )
    };
    let hero = if s.experimental_metal {
        rune_fx::metal_frame(hero, 22.0, true, t, !s.reduce_motion)
    } else {
        hero
    };
    hero.shadow(8.0, 24.0, theme::shadow(t))
}

fn top_row(s: &State, t: &Tokens) -> El {
    let location_label = location::user_label(s);
    let placeholder = if s.active_order.is_some() && !s.chat_collapsed {
        "Buscar…"
    } else {
        "Buscar productos y negocios…"
    };
    let search = crate::marketplace_ui::catalog_search(
        s,
        t,
        ["home-search", "home-search-input", "search-clear"],
        placeholder,
        |state, _| {
            state.explore_limit = PAGE_SIZE;
            crate::cloud::refresh_catalog_page_now(state);
        },
    )
    .min_w(178.0);

    let location_pill = interactive(
        row()
            .key("home-location")
            .role("button")
            .label(format!("Cambiar ubicación, actual: {}", location_label))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(40.0)
            .px(12.0)
            .gap(8.0)
            .radius(crate::ui::CONTROL_RADIUS)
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
                    .child(text(location_label.clone()).font(theme::CHIP_TITLE).color(t.text).max_w(175.0).truncate().help_when_truncated(location_label)),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 14.0).color(t.text_secondary)),
    );

    row()
        .key("home-top")
        .w_full()
        .flex_wrap()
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
        index::categories()
            .get(s.category - 1)
            .map(|c| c.name.to_owned())
    }
}

fn categories(s: &State, matches: &Matches, t: &Tokens) -> El {
    let listed = index::categories();
    let all_active = s.category == 0;

    let all_pill = interactive(
        marketplace_ui::filter_row(t, all_active, t.control)
            .key("cat-all")
            .role("button")
            .label("Todas las categorías")
            .checked(all_active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(40.0)
            .px(14.0)
            .gap(6.0)
            .radius(20.0)
            .hover_group()
            .on_press(|state: &mut State| select_category(state, 0))
            .child(text("Todas").font(theme::TAB_LABEL).color(if all_active {
                t.accent_text
            } else {
                t.text
            })),
    );

    let hint = category_count_label(matches.category_total());
    let header = row()
        .key("category-header")
        .w_full()
        .flex_wrap()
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
                    |state, tx| explore::Picker::Categories.open(state, tx),
                )),
        );

    let mut strip = crate::ui::rail("categories")
        .gap(8.0)
        .child(crate::ui::rail_item(all_pill));
    let shortcuts = listed.iter().enumerate().filter_map(|(idx, info)| {
        matches.category(info).map(|sample| (idx, sample))
    });
    for (idx, info) in shortcuts.take(16) {
        let (name, count, first_idx) = (info.name.clone(), info.count, info.first_idx);
        let selected = s.category == idx + 1;
        let fg = if selected { t.accent_text } else { t.text };
        let thumb = image_el(s.photos.as_ref().and_then(|p| p.product(first_idx)).as_ref(), t);
        let count_label = match count {
            1 => "1 producto".to_string(),
            n => format!("{n} productos"),
        };
        let aria = format!("{name}, {count_label}");
        strip = strip.child(crate::ui::rail_item(interactive(
            marketplace_ui::filter_row(t, selected, t.control)
                .key(format!("cat-{}", idx + 1))
                .role("button")
                .label(aria)
                .checked(selected)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(40.0)
                .pl(5.0)
                .pr(13.0)
                .gap(8.0)
                .radius(20.0)
                .hover_group()
                .on_press(move |state: &mut State| select_category(state, idx + 1))
                .child(
                    el().key("thumb")
                        .size(30.0, 30.0)
                        .radius(15.0)
                        .clip_rounded(15.0)
                        .fill(t.control_strong)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(thumb),
                )
                .child(text(name).font(theme::TAB_LABEL).color(fg))
                .child(
                    text(count.to_string())
                        .font(theme::CHIP_SUB)
                        .color(if selected {
                            t.accent_text
                        } else {
                            t.text_secondary
                        })
                        .group_color(if selected {
                            t.accent_text
                        } else {
                            t.text
                        }),
                ),
        )));
    }

    col()
        .key("category-section")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(strip)
}

/// "1 categoría" / "N categorías".
fn category_count_label(count: usize) -> String {
    match count {
        1 => "1 categoría".to_string(),
        n => format!("{n} categorías"),
    }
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
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .shrink()
            .h(32.0)
            .pl(11.0)
            .pr(5.0)
            .gap(6.0)
            .radius(16.0)
            .continuous_corners()
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(t.text))
            .child(
                el().size(22.0, 22.0)
                    .radius(11.0)
                    .shrink()
                    .center()
                    .fill(t.accent_soft)
                    .border(1.0, t.accent_border.alpha(0.55))
                    .border_layout()
                    .child(icon(&ARROW_RIGHT_ICON, 12.0).color(t.accent_text)),
            ),
    )
}

/// Bounded product section shared by the default home and search mode: true
/// total in the count pill, adaptive card grid and a "Ver todos"
/// hand-off that keeps the active query and filters.
fn search_results_footer(s: &State, total: usize, t: &Tokens) -> El {
    let loading = s.cloud.catalog_search_loading;
    row()
        .key("home-search-footer")
        .w_full()
        .center_y()
        .justify_center()
        .gap(12.0)
        .child(crate::ui::count_text(
            format!("{} resultados", product_count_label(total)),
            t,
        ))
        .child(crate::ui::button(
            "home-search-more",
            if loading {
                "Cargando..."
            } else {
                "Cargar más resultados"
            },
            None,
            crate::ui::ButtonTone::Secondary,
            crate::ui::ButtonSize::Compact,
            loading.then_some("Cargando más resultados"),
            t,
            |state| {
                state.explore_limit = state.explore_limit.saturating_add(PAGE_SIZE);
                crate::cloud::request_next_catalog_page(state);
            },
        ))
}

fn products_section(s: &State, matches: &Matches, t: &Tokens) -> El {
    let visible = &matches.visible;
    let searching = !s.search.text.trim().is_empty();
    let filters_active = explore::has_product_filters(s);
    let limit = if searching {
        s.explore_limit.max(1)
    } else if filters_active {
        HOME_PRODUCTS_FILTERED
    } else {
        HOME_PRODUCTS_DEFAULT
    };
    let total = visible.len();
    let count = matches.count_label(s);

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
        .gap(8.0)
        .child(count_pill(count, t));
    if total > 0 {
        meta = meta.child(see_all_action(
            "products-see-all",
            "Ver todos",
            t,
            |state, _| show_results(state),
        ));
    }

    let mut header = col()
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

    // Keep counts and navigation stationary. Advanced filters coming back
    // from Explore occupy their own rail, even for a long merchant name.
    let extra_controls = DiscoveryView::Home.control_count(s);
    if extra_controls > 0 {
        header = header.child(DiscoveryView::Home.active_filters(
            s,
            t,
            total > 0 && extra_controls > 1,
        ));
    }

    let body = if total == 0 {
        DiscoveryView::Home.empty(s, matches, t)
    } else {
        // Equal adaptive columns: `auto_fill_columns` keeps every card at one
        // column width when a filter narrows the grid to one or two products
        // (auto-fit would stretch a lone card across the whole panel).
        let mut grid = el()
            .key("product-grid")
            .w_full()
            .auto_fill_columns(crate::marketplace_ui::PRODUCT_CARD_W)
            .gap(10.0);
        for &(idx, _) in visible.iter().take(limit) {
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
        marketplace_ui::filter_row(t, fav_active, t.control)
            .key("products-fav-filter")
            .role("button")
            .label("Solo favoritos")
            .checked(fav_active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(10.0)
            .gap(5.0)
            .radius(14.0)
            .on_press(|state: &mut State| {
                state.only_favorites = !state.only_favorites;
                state.explore_limit = PAGE_SIZE;
            })
            .child(icon(&HEART_ICON, 12.0).color(if fav_active {
                t.accent_text
            } else {
                t.text_secondary
            }))
            .child(
                text("Favoritos")
                    .font(theme::TAB_LABEL)
                    .color(if fav_active {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }),
            ),
    );

    let mut sort_pills = row()
        .key("products-sort")
        .w_full()
        .center_y()
        .flex_wrap()
        .gap(6.0)
        .child(fav_toggle);
    for (idx, label) in ["Relevancia", "Precio ↑", "Precio ↓"].iter().enumerate() {
        let active = s.sort == idx;
        sort_pills = sort_pills.child(interactive(
            marketplace_ui::filter_row(t, active, t.control)
                .key(format!("sort-{idx}"))
                .role("button")
                .label(*label)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(32.0)
                .px(12.0)
                .radius(14.0)
                .on_press(move |state: &mut State| {
                    if state.sort != idx {
                        state.sort = idx;
                        state.explore_limit = PAGE_SIZE;
                    }
                })
                .child(
                    text(*label)
                        .font(theme::TAB_LABEL)
                        .color(if active {
                            t.accent_text
                        } else {
                            t.text_secondary
                        }),
                ),
        ));
    }
    sort_pills
}

/// Stretching product card for the adaptive home/search grid.
fn product_card_grid(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
    crate::marketplace_ui::product_card(
        s,
        idx,
        p,
        t,
        crate::marketplace_ui::ProductCardOptions::grid("product"),
    )
}

const BUSINESS_PREVIEW: usize = 12;

fn rank_business_strip(items: &mut [(usize, f32)]) {
    let nearest = |a: &(usize, f32), b: &(usize, f32)| {
        a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0))
    };
    if items.len() > BUSINESS_PREVIEW {
        items.select_nth_unstable_by(BUSINESS_PREVIEW, nearest);
    }
    let shown = BUSINESS_PREVIEW.min(items.len());
    items[..shown].sort_unstable_by(nearest);
}

/// Distance-sorted business strip for the default home (query empty). Cards
/// open the business storefront (`business_view`) instead of filtering.
fn businesses(s: &State, t: &Tokens) -> El {
    let visible = s.results.nearby.get(s, || {
        let category = selected_category(s);
        let products = catalog::products();
        let mut visible: Vec<(usize, f32)> = catalog::businesses()
            .iter()
            .enumerate()
            .filter(|(idx, _)| {
                category.as_deref().is_none_or(|name| {
                    index::business_products(*idx)
                        .iter()
                        .any(|&p| products[p].category == name)
                })
            })
            .map(|(idx, _)| (idx, index::business_distance(location::user_point(s), idx)))
            .collect();
        rank_business_strip(&mut visible);
        visible
    });
    let count = business_count_label(visible.len());
    let title = if location::user_point(s).is_some() {
        "Negocios cerca de ti"
    } else {
        "Negocios"
    };
    let body = if visible.is_empty() {
        empty_state(
            "Sin negocios en esta categoría",
            "Prueba con otra categoría o término de búsqueda.",
            t,
        )
    } else {
        business_strip(s, &visible, t)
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
                .flex_wrap()
                .child(section_heading("DESCUBRE", title, t))
                .child(row().center_y().gap(8.0).child(count_pill(count, t)).child(
                    see_all_action("businesses-see-all", "Ver todos", t, |state, tx| {
                        explore::Picker::Businesses.open(state, tx);
                    }),
                )),
        )
        .child(body)
}

/// Matching businesses for search mode; `None` when nothing matches so the
/// panel never renders an empty businesses error ahead of or after results.
fn search_businesses(s: &State, matched_products: &[(usize, f32)], t: &Tokens) -> Option<El> {
    let raw = s.search.text.trim();
    let folded = index::fold(raw);
    if folded.is_empty() {
        return None;
    }
    let visible = s.results.nearby.get(s, || {
        let matched: std::collections::HashSet<_> =
            matched_products.iter().map(|&(idx, _)| idx).collect();
        let filtered = explore::has_product_filters(s);
        let mut visible: Vec<(usize, f32)> = catalog::businesses()
            .iter()
            .enumerate()
            .filter(|(idx, b)| {
                // A business-name hit must not bypass a product filter.
                index::business_products(*idx)
                    .iter()
                    .any(|p| matched.contains(p))
                    || (!filtered
                        && (index::fold(&b.name).contains(&folded)
                            || index::fold(&b.category).contains(&folded)))
            })
            .map(|(idx, _)| (idx, index::business_distance(location::user_point(s), idx)))
            .collect();
        rank_business_strip(&mut visible);
        visible
    });
    if visible.is_empty() {
        return None;
    }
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
            .child(business_strip(s, &visible, t)),
    )
}

fn business_strip(s: &State, visible: &[(usize, f32)], t: &Tokens) -> El {
    let mut grid = crate::ui::rail("business-grid").gap(12.0);
    let businesses = catalog::businesses();
    for &(idx, km) in visible.iter().take(BUSINESS_PREVIEW) {
        grid = grid.child(crate::ui::rail_item(business_card(s, idx, &businesses[idx], km, t)));
    }
    grid
}

fn business_card(s: &State, idx: usize, b: &Business, km: f32, t: &Tokens) -> El {
    crate::marketplace_ui::business_card(s, idx, b, km, t)
}

/// Favoritos panel (Cliente): products hearted from the product window.
pub fn favorites_panel(s: &State, t: &Tokens, width: f32) -> El {
    if catalog::products().is_empty() || catalog::businesses().is_empty() {
        return panel_shell("panel-left", t).child(catalog_wait_panel(s, t));
    }
    let favs: std::rc::Rc<[usize]> = s.favorite_indices().into();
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
                                    .focus_ring(2.0, 2.0, t.focus)
                                    .h(32.0)
                                    .px(12.0)
                                    .radius(crate::ui::CONTROL_RADIUS)
                                    .center_y()
                                    .fill(t.control)
                                    .border(1.0, t.panel_border)
                                    .border_layout()
                                    .hover(t.hover)
                                    .hover_fill(t.control_strong)
                                    .press(t.press)
                                    .on_press(|state: &mut State, tx: &mut rune::Tx| {
                                        state.clear_favorites();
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
                .label("Sin favoritos. Guarda productos con el corazón.")
                .w_full()
                .py(28.0)
                .center()
                .gap(8.0)
                .child(
                    icon(&HEART_ICON, 32.0)
                        .color(t.text_secondary)
                        .a11y_hidden(),
                )
                .child(
                    text("Sin favoritos")
                        .font(theme::PANEL_TITLE)
                        .color(t.text),
                )
                .child(
                    text("Guarda productos con el corazón.")
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .align(Align::Center),
                )
                .child(
                    crate::ui::button(
                        "favorites-empty-action",
                        "Explorar",
                        None,
                        crate::ui::ButtonTone::Primary,
                        crate::ui::ButtonSize::Regular,
                        None,
                        t,
                        |state| state.go_to(1),
                    ),
                ),
        );
    } else {
        let keys = favs.clone();
        let tokens = *t;
        let grid = col()
            .key("favorites-grid")
            .w_full()
            .gap(12.0)
            .virtual_grid(
                favs.len(),
                (
                    crate::ui::grid_width(width, marketplace_ui::PRODUCT_CARD_W),
                    marketplace_ui::PRODUCT_CARD_H,
                ),
                move |_: &State, i| format!("product-{}", keys[i]).into(),
                move |state: &State, i| {
                    let idx = favs[i];
                    product_card_grid(state, idx, &catalog::products()[idx], &tokens)
                },
            )
            .virtual_overscan(1.0, 0.5);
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
                .focus_ring(2.0, 2.0, t.focus)
                .h(34.0)
                .px(14.0)
                .gap(6.0)
                .radius(17.0)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(explore::clear_filters)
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
