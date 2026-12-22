//! Home ("Inicio") — role-specific landing content.
//!
//! Three profiles are kept separate and never share content:
//! - Cliente: editorial marketplace home (hero with accent ambience, search,
//!   location modal, categories that actually have products, 68 products and 6
//!   businesses from the bundled catalog snapshot, sorted by distance from the
//!   selected zone).
//! - Courier admin: operations monitoring landing.
//! - Negocio: merchant dashboard landing.
//!
//! Catalog data lives in `src/catalog.rs` (generated snapshot, images bundled).

use rune::{
    Align, El, Icon, LoopSpec, ScrollSpec, SurfaceFit, col, el, icon, row, text, text_input,
};

use crate::catalog::{self, Business, Product};
use crate::icons::{
    ACTIVITY_ICON, ARROW_RIGHT_ICON, CHEVRON_DOWN_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON,
    HEART_ICON, MAP_PIN_ICON, PLUS_ICON, SEARCH_ICON, STAR_ICON, STORE_ICON, X_ICON,
};
use crate::location;
use crate::shop::CartItem;
use crate::theme::{self, Tokens};
use crate::notifications::{self, NoticeKind};
use crate::toasts::{self, ToastKind};
use crate::view::{interactive, panel_shell};
use crate::{Role, State};

const PRODUCT_CARD_W: f32 = 212.0;
const PRODUCT_PHOTO_H: f32 = 124.0;
const BUSINESS_PHOTO_H: f32 = 110.0;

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
    let content = col()
        .key("home-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(18.0)
        .child(hero(s, t))
        .child(top_row(s, t))
        .child(categories(s, t))
        .child(businesses(s, t))
        .child(products(s, t))
        .child(crate::deals::recent_section(s, t))
        .child(crate::deals::picks_section(s, t));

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

/// Small tonal capsule that reports a real count next to a section title.
fn count_pill(label: String, t: &Tokens) -> El {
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

/// Hero slide count for the home carousel.
const HERO_SLIDES: usize = 3;
const HERO_H: f32 = 224.0;
/// Visible gap between hero dot pills.
const HERO_DOT_GAP: f32 = 5.5;
/// Padding around each dot pill that turns it into a >=24x28 hit target. The
/// dots row overlaps these targets so the visible gap above stays unchanged.
const HERO_DOT_HIT_PAD: f32 = 8.5;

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

    let zone = &location::ZONES[s.zone.min(location::ZONES.len() - 1)];
    let nearest = catalog::BUSINESSES.iter().enumerate().min_by(|a, b| {
        let da = location::distance_km(zone.lat, zone.lng, a.1.lat, a.1.lng);
        let db = location::distance_km(zone.lat, zone.lng, b.1.lat, b.1.lng);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });

    let (featured_idx, featured) = catalog::PRODUCTS
        .iter()
        .enumerate()
        .find(|(_, p)| !p.options.is_empty())
        .unwrap_or((0, &catalog::PRODUCTS[0]));
    let featured_options: usize = featured.options.iter().map(|g| g.choices.len()).sum();

    let (biz_idx, biz, biz_meta) = match nearest {
        Some((idx, b)) => {
            let km = location::distance_km(zone.lat, zone.lng, b.lat, b.lng);
            let dist = format!("{km:.1} km").replace('.', ",");
            (idx, b, format!("{} min · {dist}", b.prep_minutes))
        }
        None => (0, &catalog::BUSINESSES[0], String::from("cerca de ti")),
    };

    [
        HeroSlide {
            eyebrow: "LUMON · LIMÓN",
            title: "Lo bueno,\na la vuelta.".to_string(),
            caption: format!(
                "{} productos · {} categorías · {} negocios.",
                catalog::PRODUCTS.len(),
                listed.len(),
                catalog::BUSINESSES.len()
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
            title: "Lo tuyo,\nrecién hecho.".to_string(),
            caption: format!("{cat_name} · {cat_count} productos listos para pedir."),
            cta_label: format!("Ver {cat_name}"),
            card_tag: "CATEGORÍA",
            card_title: cat_name.clone(),
            card_meta: match cat_count {
                1 => "1 producto".to_string(),
                n => format!("{n} productos"),
            },
            card_price: String::new(),
            slide_idx: cat_first,
        },
        HeroSlide {
            eyebrow: "NEGOCIO CERCA",
            title: "Tu próxima\nparada.".to_string(),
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
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(on_press)
            .child(icon(glyph, 14.0).color(t.text)),
    )
}

/// Editorial hero carousel: asymmetric headline + brand/photo pane, accent
/// wash, soft accent glow, slowly turning conic light, top hairline, a strong
/// primary CTA and slide controls (arrows + dots).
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
            .h(48.0)
            .px(20.0)
            .gap(8.0)
            .radius(16.0)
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
                    state.business_filter = Some(slide_idx);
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
            .child(icon(&ARROW_RIGHT_ICON, 15.0).color(t.on_accent)),
    );

    let secondary = interactive(
        row()
            .key("hero-secondary")
            .role("button")
            .label("Explorar todo el catálogo")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(48.0)
            .px(20.0)
            .radius(16.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.control)
            .border_layout()
            .hover_fill(t.control_strong)
            .hover_border(t.control_strong)
            .press_fill(t.press)
            .on_press(|state: &mut State| state.selected = 1)
            .child(text("Explorar todo").font(theme::BUTTON).color(t.text)),
    );

    let copy = col()
        .key("hero-copy")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(22.0)
        .py(14.0)
        .gap(4.0)
        .justify_center()
        .child(
            row().center_y().gap(8.0).child(
                row()
                    .h(22.0)
                    .px(9.0)
                    .radius(11.0)
                    .gap(5.0)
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
        .child(
            text(slide.title.clone())
                .font(theme::DISPLAY)
                .color(t.text)
                .wrap()
                .max_lines(2),
        )
        .child(
            text(slide.caption.clone())
                .font(theme::BODY)
                .color(t.text_secondary)
                .max_w(420.0)
                .truncate()
                .help_when_truncated(slide.caption.clone()),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .pt(6.0)
                .child(cta)
                .child(secondary),
        );

    let card = interactive(
        col()
            .key("hero-featured")
            .role("button")
            .label(format!("{} — {}", slide.card_title, slide.card_meta))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .absolute(-64.0, 120.0)
            .w(200.0)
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
            state.business_filter = Some(slide_idx);
            state.category = 0;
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
        .padding(10.0)
        .justify_between()
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(6.0)
                .child(
                    row()
                        .h(28.0)
                        .px(9.0)
                        .radius(14.0)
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
    let compact = s.active_order.is_some();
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
    let zone = &location::ZONES[s.zone.min(location::ZONES.len() - 1)];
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
                .on_edit(|state: &mut State| &mut state.search),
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
            .label(format!("Cambiar ubicación, actual: {}", zone.name))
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
            .on_press(|state: &mut State| state.location_modal = true)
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
                    .child(text(zone.name).font(theme::CHIP_TITLE).color(t.text)),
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
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    for (idx, product) in catalog::PRODUCTS.iter().enumerate() {
        let name = product.category;
        if name.trim().is_empty() {
            continue;
        }
        if let Some(slot) = out.iter_mut().find(|(n, _, _)| n == name) {
            slot.1 += 1;
        } else {
            out.push((name.to_string(), 1, idx));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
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
        .child(section_heading("EXPLORA", "Categorías", t))
        .child(count_pill(hint, t));

    let mut strip = row()
        .key("categories")
        .w_full()
        .scroll_x()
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

fn products(s: &State, t: &Tokens) -> El {
    let query = s.search.text.trim().to_lowercase();
    let category = selected_category(s);
    let business_filter = s
        .business_filter
        .and_then(|idx| catalog::BUSINESSES.get(idx).map(|b| b.name));

    let mut visible: Vec<(usize, &Product)> = catalog::PRODUCTS
        .iter()
        .enumerate()
        .filter(|(idx, _)| !s.only_favorites || s.favorites.contains(idx))
        .filter(|(_, p)| category.as_deref().is_none_or(|name| p.category == name))
        .filter(|(_, p)| business_filter.is_none_or(|name| p.business == name))
        .filter(|(_, p)| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.business.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
        })
        .collect();
    match s.sort {
        1 => visible.sort_by(|a, b| a.1.price.cmp(&b.1.price)),
        2 => visible.sort_by(|a, b| b.1.price.cmp(&a.1.price)),
        _ => {}
    }

    let count = match visible.len() {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };

    let mut header_right = row().key("products-meta").center_y().gap(8.0);
    if let Some(name) = business_filter {
        header_right = header_right.child(interactive(
            row()
                .key("clear-business-filter")
                .role("button")
                .label(format!("Solo {name}, quitar filtro"))
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(26.0)
                .px(10.0)
                .gap(6.0)
                .radius(13.0)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| state.business_filter = None)
                .child(
                    text(format!("Solo {name}"))
                        .font(theme::CHIP_SUB)
                        .color(t.accent_text)
                        .truncate()
                        .help_when_truncated(format!("Solo {name}")),
                ),
        ));
    }
    header_right = header_right.child(count_pill(count, t));

    let fav_active = s.only_favorites;
    let fav_toggle = interactive(
        row().key("products-fav-filter")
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
            .hover_fill(if fav_active { t.accent_hover } else { t.control_strong })
            .on_press(|state: &mut State| state.only_favorites = !state.only_favorites)
            .child(icon(&HEART_ICON, 12.0).color(if fav_active {
                t.on_accent
            } else {
                t.text_secondary
            }))
            .child(
                text("Favoritos")
                    .font(theme::TAB_LABEL)
                    .color(if fav_active { t.on_accent } else { t.text_secondary }),
            ),
    );

    let mut sort_pills = row().key("products-sort").center_y().gap(6.0).child(fav_toggle);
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

    let header = row()
        .key("products-header")
        .w_full()
        .center_y()
        .justify_between()
        .flex_wrap()
        .gap(8.0)
        .child(section_heading("CERCA DE TI", "Productos", t))
        .child(
            row()
                .key("products-header-right")
                .center_y()
                .gap(10.0)
                .child(header_right)
                .child(sort_pills),
        );

    let body = if visible.is_empty() {
        col()
            .key("products-empty")
            .role("status")
            .label("Sin productos con estos filtros. Prueba con otra categoría, negocio o término de búsqueda.")
            .w_full()
            .py(20.0)
            .center()
            .gap(8.0)
            .child(
                text("Sin productos con estos filtros")
                    .font(theme::PANEL_TITLE)
                    .color(t.text),
            )
            .child(
                text("Prueba con otra categoría, negocio o término de búsqueda.")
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
    } else {
        let mut grid = row().key("product-grid").w_full().flex_wrap().gap(10.0);
        for (idx, product) in visible {
            grid = grid.child(product_card(s, idx, product, t));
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

fn product_card(s: &State, idx: usize, p: &Product, t: &Tokens) -> El {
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
            .absolute(PRODUCT_CARD_W - 8.0 - 26.0, 8.0)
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
            .absolute(PRODUCT_CARD_W - 8.0 - 28.0, PRODUCT_PHOTO_H - 8.0 - 28.0)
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
    interactive(
        col()
            .key(format!("product-{idx}"))
            .role("button")
            .label(card_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .w(PRODUCT_CARD_W)
            .h(240.0)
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
                    .child(if has_options {
                        row()
                            .key("product-options-pill")
                            .absolute(8.0, 8.0)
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
                    .child(
                        row()
                            .key("product-price-pill")
                            .absolute(8.0, PRODUCT_PHOTO_H - 8.0 - 24.0)
                            .h(24.0)
                            .px(8.0)
                            .radius(12.0)
                            .center_y()
                            .fill(t.panel)
                            .border(1.0, t.panel_border)
                            .border_layout()
                            .child(text(price.clone()).font(theme::PRICE).color(t.text)),
                    )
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
                        text(p.category.to_uppercase())
                            .font(theme::EYEBROW)
                            .color(t.accent_text)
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
                    ),
            ),
    )
}

fn businesses(s: &State, t: &Tokens) -> El {
    let query = s.search.text.trim().to_lowercase();
    let category = selected_category(s);
    let zone = &location::ZONES[s.zone.min(location::ZONES.len() - 1)];

    let mut visible: Vec<(usize, &Business, f32)> = catalog::BUSINESSES
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            category.as_deref().is_none_or(|name| {
                catalog::PRODUCTS
                    .iter()
                    .any(|p| p.business == b.name && p.category == name)
            })
        })
        .filter(|(_, b)| {
            query.is_empty()
                || b.name.to_lowercase().contains(&query)
                || b.category.to_lowercase().contains(&query)
        })
        .map(|(idx, b)| {
            let km = location::distance_km(zone.lat, zone.lng, b.lat, b.lng);
            (idx, b, km)
        })
        .collect();
    visible.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    let count = match visible.len() {
        1 => "1 negocio".to_string(),
        n => format!("{n} negocios"),
    };

    let body = if visible.is_empty() {
        let (title, hint) = if s.search.text.trim().is_empty() {
            (
                "Sin negocios en esta categoría",
                "Prueba con otra categoría o término de búsqueda.",
            )
        } else {
            (
                "Sin negocios con esta búsqueda",
                "Prueba con otro término o limpia los filtros.",
            )
        };
        empty_state(title, hint, t)
    } else {
        let mut grid = row().key("business-grid").w_full().scroll_x().gap(10.0);
        for (idx, business, km) in visible {
            grid = grid.child(business_card(s, idx, business, km, t));
        }
        grid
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
                .child(section_heading("DESCUBRE", "Negocios cerca de ti", t))
                .child(count_pill(count, t)),
        )
        .child(body)
}

fn business_card(s: &State, idx: usize, b: &Business, km: f32, t: &Tokens) -> El {
    let photo = s.photos.as_ref().and_then(|photos| photos.business(idx));
    let active = s.business_filter == Some(idx);
    let dist = format!("{km:.1} km").replace('.', ",");
    let meta = format!("{} min · {dist}", b.prep_minutes);
    let rating = format_rating(b.rating, b.rating_count);
    let product_count = catalog::PRODUCTS
        .iter()
        .filter(|p| p.business == b.name)
        .count();
    let product_label = match product_count {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };
    let address = if b.address.trim().is_empty() {
        b.city
    } else {
        b.address
    };
    let status = if active {
        String::from("Filtrando")
    } else {
        product_label.clone()
    };
    let action = if active {
        format!("Quitar filtro de {}", b.name)
    } else {
        format!("Ver productos de {}", b.name)
    };
    let card_label = format!(
        "{action} — {} — {rating} — {} — {meta} — {status} — {address} — {dist}",
        b.name, b.category
    );

    let mut photo_el = el()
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
        );
    if active {
        photo_el = photo_el.child(
            row()
                .key("biz-active-mark")
                .absolute(8.0, BUSINESS_PHOTO_H - 8.0 - 22.0)
                .h(22.0)
                .px(8.0)
                .radius(11.0)
                .center_y()
                .fill(t.accent)
                .border(1.0, t.accent)
                .border_layout()
                .child(text("Filtrando").font(theme::CHIP_SUB).color(t.on_accent)),
        );
    } else {
        photo_el = photo_el.child(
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
    }

    interactive(
        col()
            .key(format!("business-{idx}"))
            .role("button")
            .label(card_label)
            .checked(active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .w(252.0)
            .radius(14.0)
            .fill(if active { t.control_strong } else { t.control })
            .border(1.0, if active { t.accent } else { t.panel_border })
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .hover_border(if active {
                t.accent
            } else {
                t.accent.alpha(0.5)
            })
            .press(t.press)
            .on_press(move |state: &mut State| {
                if state.business_filter == Some(idx) {
                    state.business_filter = None;
                } else {
                    state.business_filter = Some(idx);
                    state.category = 0;
                    state.search.replace_text("");
                }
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
                                row()
                                    .h(20.0)
                                    .px(7.0)
                                    .radius(10.0)
                                    .center_y()
                                    .fill(t.accent_soft)
                                    .child(
                                        text(b.category)
                                            .font(theme::CHIP_SUB)
                                            .color(t.accent_text)
                                            .truncate()
                                            .help_when_truncated(b.category),
                                    ),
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
        .filter_map(|idx| catalog::PRODUCTS.get(*idx).map(|p| (*idx, p)))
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
                    row().center_y().gap(8.0)
                        .child(text(count).font(theme::CAPTION).color(t.text_secondary))
                        .child(if favs.is_empty() {
                            el().key("favorites-clear").hidden(true)
                        } else {
                            interactive(
                                row().key("favorites-clear")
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
                            .on_press(|state: &mut State| state.selected = 1)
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
