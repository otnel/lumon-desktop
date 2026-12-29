//! Command deck — titlebar capsule trigger + `Ctrl K` search center.
//!
//! Opened from the titlebar (`command_button`) and mounted by the shell over
//! the workspace (`command_palette`). A 640×520 dialog: 60 px search header
//! with Enter/arrow/Esc keycaps, then a scrolling list grouped in fixed order —
//! BÚSQUEDAS RECIENTES (only while the query is empty), ACCIONES, CATEGORÍAS,
//! NEGOCIOS, PRODUCTOS — with count badges, filtered by accent-folded
//! word-prefix matching, ranked per group and capped at 12 rows. Catalog
//! groups appear once a query is typed, and only in the Cliente profile;
//! catalog entries come from `src/catalog.rs`. Activating a row or submitting
//! a non-empty query records the original trimmed query in the session's
//! recent-search history (dedup, newest first, max 6), and a
//! "Ver resultados en Explorar" action hands the original query to Explorar.
//! Every action updates state, closes the deck and clears the query.

use std::rc::Rc;

use rune::{
    Align, Curve, Easing, El, Icon, Key, KeyEvent, ScrollSpec, Transition, Tx, col, el, icon, row,
    spacer, text, text_input,
};

use crate::catalog;
use crate::home;
use crate::icons::{
    ACTIVITY_ICON, ARROW_RIGHT_ICON, BAG_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON, CLOCK_ICON,
    COMMAND_ICON, COMPASS_ICON, HEART_ICON, HOME_ICON, INFO_ICON, MAP_PIN_ICON, MONITOR_ICON,
    MOON_ICON, ORDERS_ICON, PALETTE_ICON, PRODUCTS_ICON, SEARCH_ICON, SETTINGS_ICON, STORE_ICON,
    SUN_ICON, TAG_ICON, USER_ICON, X_ICON,
};
use crate::shop::Flow;
use crate::theme::{self, Appearance, ThemeStyle, Tokens};
use crate::view::interactive;
use crate::{Role, State};

const MAX_RESULTS: usize = 12;
const MAX_RECENT_SEARCHES: usize = 6;

/// Lowercases and strips Spanish diacritics so typed queries match accented
/// catalog names (`panaderia` → `panadería`, `pina` → `piña`).
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            _ => c,
        })
        .collect()
}

/// Moves a non-empty trimmed query to the front of the session's recent-search
/// history, dropping duplicates and keeping at most six entries.
pub(crate) fn record_search(state: &mut State, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() || state.role != Role::Cliente {
        return;
    }
    state.recent_searches.retain(|entry| entry != trimmed);
    state.recent_searches.insert(0, trimmed.to_string());
    state.recent_searches.truncate(MAX_RECENT_SEARCHES);
}

/// Lower scores rank first: 0 exact, 1 prefix, 2 word-prefix, 3 substring.
/// `None` means the folded query does not match the folded haystack.
fn match_score(haystack: &str, query: &str) -> Option<u8> {
    if haystack == query {
        Some(0)
    } else if haystack.starts_with(query) {
        Some(1)
    } else if haystack
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(query))
    {
        Some(2)
    } else if haystack.contains(query) {
        Some(3)
    } else {
        None
    }
}

/// Scores ordered fields (product name → business → category) so a match in an
/// earlier field always outranks a weaker match in a later one.
fn field_score(fields: &[&str], query: &str) -> Option<u8> {
    fields
        .iter()
        .enumerate()
        .find_map(|(i, field)| match_score(field, query).map(|score| score + (i as u8) * 4))
}

/// Best score across an action's label and its keyword word/phrase aliases.
fn keyword_score(label: &str, keywords: &[&str], query: &str) -> Option<u8> {
    let mut best = match_score(&fold(label), query);
    for keyword in keywords {
        if let Some(score) = match_score(&fold(keyword), query) {
            best = Some(best.map_or(score, |current| current.min(score)));
        }
    }
    best
}

/// Titlebar capsule that opens the command deck.
pub fn command_button(_s: &State, t: &Tokens) -> El {
    interactive(
        row()
            .key("command-open")
            .role("button")
            .label("Abrir buscador de comandos")
            .help("Buscar y comandos")
            .help_keys(["Ctrl", "K"])
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .no_window_drag()
            .h(32.0)
            .pl(5.0)
            .pr(6.0)
            .radius(16.0)
            .continuous_corners()
            .gap(6.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| state.command_open = true)
            .child(
                el().size(24.0, 24.0)
                    .radius(8.0)
                    .shrink()
                    .center()
                    .fill(t.accent_soft)
                    .border(1.0, t.accent_border.alpha(0.45))
                    .border_layout()
                    .child(icon(&COMMAND_ICON, 13.0).color(t.accent_text)),
            )
            .child(text("Comandos").font(theme::TAB_LABEL).color(t.text_secondary))
            .child(
                crate::rune_fx::plastic(
                    row()
                        .key("command-keycap")
                        .h(20.0)
                        .px(6.0)
                        .radius(6.0)
                        .continuous_corners()
                        .center_y()
                        .fill(t.control_strong)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(text("Ctrl K").font(theme::CHIP_SUB).color(t.text_secondary)),
                ),
            ),
    )
}

type RowAction = Rc<dyn Fn(&mut State)>;

/// One ranked candidate within a group, kept with its `(score, order)` until
/// every group is sorted and emitted in fixed group order.
struct Candidate {
    score: u8,
    order: usize,
    glyph: &'static Icon,
    label: String,
    caption: String,
    action: RowAction,
}

/// Adds a candidate when the matched score is `Some`, preserving insertion
/// order as the stable tie-breaker.
fn add_candidate(
    items: &mut Vec<Candidate>,
    score: Option<u8>,
    glyph: &'static Icon,
    label: impl Into<String>,
    caption: impl Into<String>,
    action: impl Fn(&mut State) + 'static,
) {
    let Some(score) = score else {
        return;
    };
    let order = items.len();
    items.push(Candidate {
        score,
        order,
        glyph,
        label: label.into(),
        caption: caption.into(),
        action: Rc::new(action),
    });
}

/// Sorts a group's candidates by `(score, original order)` and emits rows
/// through `result_row` in that order so the 12-row cap keeps the strongest
/// matches.
fn render_group(
    mut candidates: Vec<Candidate>,
    cursor: &mut usize,
    primary: &mut Option<RowAction>,
    t: &Tokens,
) -> Vec<El> {
    candidates.sort_by_key(|candidate| (candidate.score, candidate.order));
    let mut rows = Vec::new();
    for candidate in candidates {
        if *cursor >= MAX_RESULTS {
            break;
        }
        if let Some(el) = result_row(
            cursor,
            primary,
            candidate.glyph,
            candidate.label,
            candidate.caption,
            t,
            candidate.action,
        ) {
            rows.push(el);
        }
    }
    rows
}

/// One result row (`cmd-{n}`): icon in a 28 px accent-soft circle, label,
/// secondary caption and a muted trailing arrow. Executes its action, then
/// closes the deck and clears the query. The first visible row is kept in
/// `primary`, marked as selected/Enter-target, and is the roving focus group's
/// entry stop. Returns `None` once the 12-row cap is reached.
fn result_row(
    cursor: &mut usize,
    primary: &mut Option<RowAction>,
    glyph: &'static Icon,
    label: String,
    caption: String,
    t: &Tokens,
    action: RowAction,
) -> Option<El> {
    if *cursor >= MAX_RESULTS {
        return None;
    }
    let idx = *cursor;
    *cursor += 1;
    let a11y_label = format!("{label}, {caption}");
    let run: RowAction = Rc::new(move |state: &mut State| {
        let typed = state.command_query.text.trim().to_string();
        if !typed.is_empty() {
            record_search(state, &typed);
        }
        action(state);
        state.command_open = false;
        state.command_query.replace_text("");
    });
    if idx == 0 {
        *primary = Some(Rc::clone(&run));
    }
    let selected = idx == 0;
    let press_run = Rc::clone(&run);
    Some(interactive(
        row()
            .key(format!("cmd-{idx}"))
            .role("button")
            .label(a11y_label)
            .focusable(true)
            .focus_selected(selected)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .focus_fill(t.control)
            .w_full()
            .h(44.0)
            .px(12.0)
            .radius(12.0)
            .continuous_corners()
            .center_y()
            .gap(10.0)
            .fill(if selected {
                t.control.alpha(0.92)
            } else {
                t.panel.alpha(0.45)
            })
            .border(1.0, if selected {
                t.accent_border.alpha(0.75)
            } else {
                t.panel_border.alpha(0.55)
            })
            .border_layout()
            .hover_fill(t.control)
            .hover(t.hover)
            .press(t.press)
            .hover_group()
            .on_press(move |state: &mut State| press_run(state))
            .child(
                el().size(28.0, 28.0)
                    .radius(9.0)
                    .continuous_corners()
                    .fill(t.accent_soft)
                    .border(1.0, t.accent_border.alpha(0.45))
                    .border_layout()
                    .center()
                    .child(icon(glyph, 15.0).color(t.accent_text)),
            )
            .child(
                text(label)
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                text(caption)
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .max_w(220.0)
                    .truncate(),
            )
            .child(
                icon(&ARROW_RIGHT_ICON, 14.0)
                    .color(t.text_secondary)
                    .group_color(t.text),
            ),
    ))
}

/// Appends a labelled group column only when it has visible rows. Group
/// headers are uppercase eyebrow labels with a count badge of shown rows.
fn add_group(parent: El, key: &str, title: &str, count: usize, rows: Vec<El>, t: &Tokens) -> El {
    if rows.is_empty() {
        return parent;
    }
    let mut group = col()
        .key(format!("cmd-group-{key}"))
        .role("group")
        .label(format!("{title}, {count}"))
        .w_full()
        .gap(4.0)
        .child(
            row()
                .key("cmd-group-label")
                .w_full()
                .center_y()
                .gap(8.0)
                .px(12.0)
                .pt(10.0)
                .pb(4.0)
                .child(
                    text(title.to_string())
                        .font(theme::EYEBROW)
                        .color(t.text_secondary),
                )
                .child(spacer())
                .child(
                    row()
                        .key(format!("cmd-group-count-{key}"))
                        .h(18.0)
                        .min_w(18.0)
                        .px(5.0)
                        .radius(9.0)
                        .center_y()
                        .justify_center()
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(format!("{count}"))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                ),
        );
    for child in rows {
        group = group.child(child);
    }
    parent.child(group)
}

/// Static keycap + caption hint shown in the palette search header.
fn key_hint(key: &'static str, keys: &'static str, caption: &'static str, t: &Tokens) -> El {
    row()
        .key(key)
        .gap(6.0)
        .center_y()
        .child(
            row()
                .h(24.0)
                .px(8.0)
                .radius(7.0)
                .center_y()
                .fill(t.control_strong)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(text(keys).font(theme::CHIP_SUB).color(t.text)),
        )
        .child(text(caption).font(theme::CAPTION).color(t.text_secondary))
}

/// Command deck modal: 60 px search header with key hints over a scrolling,
/// grouped result list, mounted on a modal scrim.
pub fn command_palette(s: &State, t: &Tokens) -> El {
    let raw_query = s.command_query.text.trim().to_string();
    let query = fold(&raw_query);
    let mut cursor = 0usize;
    let mut primary: Option<RowAction> = None;

    // ACCIONES — navigation + global shell actions. Cliente nav slots:
    // 0 Inicio, 1 Explorar, 2 Pedidos, 3 Favoritos, 4 Ajustes. Cliente-only
    // rows and catalog groups stay out of the Negocio and Courier admin shells.
    let mut action_candidates: Vec<Candidate> = Vec::new();
    if s.role == Role::Cliente {
        let nav: [(&'static str, usize, &'static Icon, &[&str]); 5] = [
            ("Ir a Inicio", 0, &HOME_ICON, &["inicio"]),
            ("Ir a Explorar", 1, &COMPASS_ICON, &["explorar"]),
            ("Ir a Pedidos", 2, &ORDERS_ICON, &["pedidos"]),
            ("Ir a Favoritos", 3, &HEART_ICON, &["favoritos"]),
            ("Ir a Ajustes", 4, &SETTINGS_ICON, &["ajustes"]),
        ];
        for (label, target, glyph, keywords) in nav {
            add_candidate(
                &mut action_candidates,
                keyword_score(label, keywords, &query),
                glyph,
                label,
                "Cliente",
                move |state: &mut State| state.go_to(target),
            );
        }
        add_candidate(
            &mut action_candidates,
            keyword_score("Abrir carrito", &["carrito"], &query),
            &BAG_ICON,
            "Abrir carrito",
            "Cliente",
            |state: &mut State| state.flow = Some(Flow::default()),
        );
        add_candidate(
            &mut action_candidates,
            keyword_score(
                "Cambiar ubicación",
                &["ubicacion", "cambiar ubicacion"],
                &query,
            ),
            &MAP_PIN_ICON,
            "Cambiar ubicación",
            "Ubicación",
            |state: &mut State| crate::location::open_modal(state),
        );
        if !query.is_empty() {
            add_candidate(
                &mut action_candidates,
                keyword_score(
                    "Ver solo favoritos",
                    &["favoritos", "solo favoritos", "filtro"],
                    &query,
                ),
                &HEART_ICON,
                "Ver solo favoritos",
                "Inicio · filtro de productos",
                |state: &mut State| {
                    state.go_to(0);
                    crate::explore::reset_product_filters(state);
                    state.search.replace_text("");
                    state.only_favorites = true;
                },
            );
        }
        // Carousel jumps stay out of the default deck and single-letter noise.
        if query.chars().count() >= 2 {
            add_candidate(
                &mut action_candidates,
                keyword_score(
                    "Siguiente destacado",
                    &["siguiente", "destacado", "hero", "carrusel"],
                    &query,
                ),
                &CHEVRON_RIGHT_ICON,
                "Siguiente destacado",
                format!("Inicio · {} / 3", (s.hero_slide % 3) + 1),
                |state: &mut State| {
                    state.go_to(0);
                    state.hero_slide = (state.hero_slide + 1) % 3;
                },
            );
            add_candidate(
                &mut action_candidates,
                keyword_score(
                    "Anterior destacado",
                    &["anterior", "destacado", "hero", "carrusel"],
                    &query,
                ),
                &CHEVRON_LEFT_ICON,
                "Anterior destacado",
                format!("Inicio · {} / 3", (s.hero_slide % 3) + 1),
                |state: &mut State| {
                    state.go_to(0);
                    state.hero_slide = (state.hero_slide + 2) % 3;
                },
            );
        }
        if !s.recent.is_empty() && !query.is_empty() {
            add_candidate(
                &mut action_candidates,
                keyword_score(
                    "Limpiar vistos recientemente",
                    &["limpiar", "recientes", "historial", "vistos"],
                    &query,
                ),
                &X_ICON,
                "Limpiar vistos recientemente",
                format!("{} productos · Inicio", s.recent.len()),
                |state: &mut State| state.recent.clear(),
            );
        }
    }
    // Query hand-off: jump to Explorar with the original (unfolded) wording.
    if !query.is_empty() && s.role == Role::Cliente {
        let term = raw_query.clone();
        add_candidate(
            &mut action_candidates,
            Some(4),
            &SEARCH_ICON,
            "Ver resultados en Explorar",
            "Todas las coincidencias",
            move |state: &mut State| {
                crate::explore::reset_product_filters(state);
                state.search.replace_text(term.clone());
                state.disclosure.narrow_filters = false;
                state.go_to(1);
            },
        );
    }
    add_candidate(
        &mut action_candidates,
        keyword_score("Ver introducción", &["introduccion", "guia"], &query),
        &INFO_ICON,
        "Ver introducción",
        "Guía rápida",
        |state: &mut State| state.onboarding = true,
    );
    for style in ThemeStyle::ALL {
        if style == s.theme_style {
            continue;
        }
        let label = format!("Usar tema {}", style.label());
        let keywords: &[&str] = match style {
            ThemeStyle::Mono => &["tema", "carbon", "carbón", "monocromo", "mono", "blanco", "negro", "crema"],
            ThemeStyle::Color => &["tema", "crema", "color", "papel", "tostado"],
            ThemeStyle::Emerald => &["tema", "matcha", "oliva", "esmeralda", "verde", "menta"],
            ThemeStyle::Sunset => &["tema", "terracota", "atardecer", "coral", "naranja", "arcilla"],
            ThemeStyle::Violet => &["tema", "cafe", "café", "violeta", "cafetería", "espresso", "cacao", "morado"],
            ThemeStyle::Cobalt => &["tema", "cobalto", "cobalt", "azul", "ultramar", "marino"],
            ThemeStyle::Gray => &["tema", "gris", "gray", "blanco", "negro", "neutral", "neutro", "monocromo"],
        };
        add_candidate(
            &mut action_candidates,
            keyword_score(&label, keywords, &query),
            &PALETTE_ICON,
            label,
            format!("Tema actual: {}", s.theme_style.label()),
            move |state: &mut State| state.set_theme_style(style),
        );
    }
    let theme_next = s.theme_style.next();
    let theme_label = format!("Cambiar tema a {}", theme_next.label());
    add_candidate(
        &mut action_candidates,
        keyword_score(
            &theme_label,
            &["tema", "color", "siguiente", "paleta", "carbón", "crema", "terracota", "matcha", "café", "cobalto", "cobalt", "azul", "gris", "blanco", "negro"],
            &query,
        ),
        &PALETTE_ICON,
        theme_label.clone(),
        format!("Tema actual: {}", s.theme_style.label()),
        move |state: &mut State| state.set_theme_style(theme_next),
    );
    for appearance in Appearance::ALL {
        if appearance == s.appearance {
            continue;
        }
        let label = format!("Usar apariencia {}", appearance.label());
        let keywords: &[&str] = match appearance {
            Appearance::System => &["apariencia", "sistema", "automatico"],
            Appearance::Light => &["apariencia", "claro", "clara", "dia", "luz"],
            Appearance::Dark => &["apariencia", "oscuro", "oscura", "noche"],
        };
        add_candidate(
            &mut action_candidates,
            keyword_score(&label, keywords, &query),
            match appearance {
                Appearance::System => &MONITOR_ICON,
                Appearance::Light => &SUN_ICON,
                Appearance::Dark => &MOON_ICON,
            },
            label,
            format!("Apariencia actual: {}", s.appearance.label()),
            move |state: &mut State| state.set_appearance(appearance),
        );
    }
    for accent in crate::theme::AccentStyle::ALL {
        if accent == s.accent {
            continue;
        }
        let label = format!("Usar acento {}", accent.label());
        add_candidate(
            &mut action_candidates,
            keyword_score(
                &label,
                &["acento", "color", "naranja", "cobre", "rojo", "azafran", "oliva", "vino", "cobalto", "cobalt", "azul", "gris", "blanco", "negro"],
                &query,
            ),
            &PALETTE_ICON,
            label,
            format!("Acento actual: {}", s.accent.label()),
            move |state: &mut State| state.set_accent(accent),
        );
    }
    // Motion row also stays out of the default deck and single-letter noise.
    if query.chars().count() >= 2 {
        let motion_label = if s.reduce_motion {
            "Usar movimiento del sistema"
        } else {
            "Reducir movimiento"
        };
        add_candidate(
            &mut action_candidates,
            keyword_score(
                motion_label,
                &[
                    "reducir",
                    "movimiento",
                    "reducido",
                    "animacion",
                    "animaciones",
                    "sistema",
                ],
                &query,
            ),
            &ACTIVITY_ICON,
            motion_label,
            format!(
                "Movimiento actual: {}",
                if s.reduce_motion {
                    "Reducido"
                } else {
                    "Sistema"
                }
            ),
            |state: &mut State| state.reduce_motion = !state.reduce_motion,
        );
    }
    add_candidate(
        &mut action_candidates,
        keyword_score("Cambiar perfil", &["perfil"], &query),
        &USER_ICON,
        "Cambiar perfil",
        "Perfil",
        |state: &mut State| {
            if state.account.is_some() {
                crate::auth::sign_out(state);
            } else {
                state.cycle_profile();
            }
        },
    );

    // CATEGORÍAS / NEGOCIOS / PRODUCTOS — catalog search, only while a query
    // is typed so the default deck is one complete ACCIONES group.
    let mut category_candidates: Vec<Candidate> = Vec::new();
    let mut business_candidates: Vec<Candidate> = Vec::new();
    let mut product_candidates: Vec<Candidate> = Vec::new();
    if s.role == Role::Cliente && !query.is_empty() {
        for (idx, (name, count, _)) in home::product_categories().into_iter().enumerate() {
            let score = match_score(&fold(&name), &query);
            let caption = match count {
                1 => "1 producto".to_string(),
                n => format!("{n} productos"),
            };
            add_candidate(
                &mut category_candidates,
                score,
                &TAG_ICON,
                name,
                caption,
                move |state: &mut State| {
                    state.go_to(0);
                    crate::explore::reset_product_filters(state);
                    state.search.replace_text("");
                    state.category = idx + 1;
                },
            );
        }

        // NEGOCIOS — bundled businesses matched by name or category.
        for (idx, business) in catalog::businesses().iter().enumerate() {
            let name = fold(&business.name);
            let category = fold(&business.category);
            let score = field_score(&[name.as_str(), category.as_str()], &query);
            add_candidate(
                &mut business_candidates,
                score,
                &STORE_ICON,
                business.name.clone(),
                format!("{} min · {}", business.prep_minutes, business.city),
                move |state: &mut State| state.open_storefront(idx),
            );
        }

        // PRODUCTOS — score the product name first, then its business name and
        // the business category, so product-name hits outrank business-only hits.
        for (idx, product) in catalog::products().iter().enumerate() {
            let name = fold(&product.name);
            let business = fold(&product.business);
            let business_category = catalog::businesses()
                .iter()
                .find(|entry| entry.name == product.business)
                .map(|entry| fold(&entry.category));
            let mut fields: Vec<&str> = vec![name.as_str(), business.as_str()];
            if let Some(category) = &business_category {
                fields.push(category.as_str());
            }
            let score = field_score(&fields, &query);
            add_candidate(
                &mut product_candidates,
                score,
                &PRODUCTS_ICON,
                product.name.clone(),
                format!(
                    "{} · {}",
                    home::format_price(product.price),
                    product.business
                ),
                move |state: &mut State| {
                    state.business_view = None;
                    state.open_product(idx);
                },
            );
        }
    }

    // BÚSQUEDAS RECIENTES — only in the empty-query default deck, newest first.
    let mut recent_candidates: Vec<Candidate> = Vec::new();
    if s.role == Role::Cliente && query.is_empty() {
        for term in s
            .recent_searches
            .iter()
            .filter(|term| !term.trim().is_empty())
            .take(3)
        {
            let term = term.clone();
            let label = term.clone();
            add_candidate(
                &mut recent_candidates,
                Some(0),
                &CLOCK_ICON,
                label,
                "Búsqueda reciente",
                move |state: &mut State| {
                    crate::explore::reset_product_filters(state);
                    state.search.replace_text(term.clone());
                    state.disclosure.narrow_filters = false;
                    state.go_to(1);
                },
            );
        }
    }

    // Sort and emit each group before the next so the global 12-row cap keeps
    // the strongest matches in the fixed Búsquedas recientes → Acciones →
    // Categorías → Negocios → Productos order.
    let recent_rows = render_group(recent_candidates, &mut cursor, &mut primary, t);
    let action_rows = render_group(action_candidates, &mut cursor, &mut primary, t);
    let category_rows = render_group(category_candidates, &mut cursor, &mut primary, t);
    let business_rows = render_group(business_candidates, &mut cursor, &mut primary, t);
    let product_rows = render_group(product_candidates, &mut cursor, &mut primary, t);

    let mut results = col()
        .key("command-results")
        .focus_group()
        .focus_group_wrap(false)
        .focus_group_active("cmd-0")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(6.0)
        .px(10.0)
        .pt(6.0)
        .pb(12.0);
    if cursor > 0 {
        let recent_count = recent_rows.len();
        let action_count = action_rows.len();
        let category_count = category_rows.len();
        let business_count = business_rows.len();
        let product_count = product_rows.len();
        results = add_group(
            results,
            "recientes",
            "BÚSQUEDAS RECIENTES",
            recent_count,
            recent_rows,
            t,
        );
        results = add_group(
            results,
            "acciones",
            "ACCIONES",
            action_count,
            action_rows,
            t,
        );
        results = add_group(
            results,
            "categorias",
            "CATEGORÍAS",
            category_count,
            category_rows,
            t,
        );
        results = add_group(
            results,
            "negocios",
            "NEGOCIOS",
            business_count,
            business_rows,
            t,
        );
        results = add_group(
            results,
            "productos",
            "PRODUCTOS",
            product_count,
            product_rows,
            t,
        );
    }

    let _ = s.role;
    let body = if cursor == 0 {
        col()
            .key("command-empty")
            .role("status")
            .grow(1.0)
            .w_full()
            .center()
            .gap(8.0)
            .child(
                el().size(64.0, 64.0)
                    .radius(20.0)
                    .continuous_corners()
                    .center()
                    .radial_gradient(
                        [0.5, 0.4],
                        46.0,
                        [
                            (0.0, t.accent_soft),
                            (0.62, t.panel_alt),
                            (1.0, t.control),
                        ],
                    )
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .shadow(3.0, 10.0, theme::shadow(t).alpha(0.55))
                    .child(icon(&SEARCH_ICON, 26.0).color(t.accent_text)),
            )
            .child(
                text("Sin resultados")
                    .font(theme::PANEL_TITLE)
                    .color(t.text),
            )
            .child(
                text("Prueba con otra palabra.")
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .max_w(340.0)
                    .wrap()
                    .align(Align::Center),
            )
            .child(interactive(
                row()
                    .key("command-empty-clear")
                    .role("button")
                    .label("Limpiar búsqueda")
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
                    .on_press(|state: &mut State, tx: &mut Tx| {
                        state.command_query.replace_text("");
                        tx.focus("command-input", false);
                    })
                    .child(icon(&X_ICON, 12.0).color(t.accent_text))
                    .child(
                        text("Limpiar búsqueda")
                            .font(theme::TAB_LABEL)
                            .color(t.accent_text),
                    ),
            ))
    } else {
        results
    };

    let esc = interactive(
        row()
            .key("command-esc")
            .role("button")
            .label("Cerrar buscador")
            .help("Cerrar")
            .help_keys(["Esc"])
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .h(24.0)
            .px(8.0)
            .radius(7.0)
            .center_y()
            .fill(t.control_strong)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.command_open = false;
                state.command_query.replace_text("");
            })
            .child(text("Esc").font(theme::CHIP_SUB).color(t.text)),
    );

    let mut search = row()
        .key("command-search")
        .w_full()
        .h(60.0)
        .px(16.0)
        .gap(11.0)
        .center_y()
        .child(
            el().size(30.0, 30.0)
                .radius(10.0)
                .shrink()
                .center()
                .fill(t.accent_soft)
                .border(1.0, t.accent_border.alpha(0.5))
                .border_layout()
                .child(icon(&SEARCH_ICON, 15.0).color(t.accent_text)),
        )
        .child(
            text_input(&s.command_query, theme::BODY)
                .key("command-input")
                .label("Buscar comandos")
                .placeholder(
                    "Busca acciones, productos, negocios, categorías…",
                    t.text_secondary,
                )
                .color(t.text)
                .align_y(Align::Center)
                .single_line()
                .autofocus()
                .focus_ring(1.5, 1.0, t.focus)
                .grow(1.0)
                .shrink()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.command_query)
                .on_submit(move |state: &mut State, _| {
                    if let Some(run) = &primary {
                        run(state);
                    } else {
                        let typed = state.command_query.text.trim().to_string();
                        if !typed.is_empty() {
                            record_search(state, &typed);
                        }
                    }
                }),
        );
    if !query.is_empty() {
        search = search.child(interactive(
            el().key("command-clear")
                .role("button")
                .label("Limpiar búsqueda")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(1.5, 1.0, t.focus)
                .size(26.0, 26.0)
                .radius(13.0)
                .center()
                .fill(t.control_strong)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State, tx: &mut Tx| {
                    state.command_query.replace_text("");
                    tx.focus("command-input", false);
                })
                .child(icon(&X_ICON, 13.0).color(t.text_secondary)),
        ));
    }
    search = search.child(key_hint("command-arrows-hint", "↑ ↓", "navegar", t));
    search = search.child(key_hint("command-enter-hint", "Enter", "abrir", t));
    search = search.child(esc);

    let divider = el()
        .key("command-divider")
        .w_full()
        .h(1.0)
        .fill(t.panel_border);

    let has_rows = cursor > 0;
    let dialog = col()
        .key("command-dialog")
        .role("dialog")
        .label("Buscar y comandos")
        .w(640.0)
        .h(520.0)
        .radius(20.0)
        .fill(t.panel.alpha(0.86))
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 44.0, theme::shadow(t))
        .clip_rounded(20.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .on_key_preview(move |_state: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if has_rows && ev.key == Key::Down && tx.focused() == Some("command-input") {
                tx.focus("cmd-0", true);
                return true;
            }
            false
        })
        .modal_tx(true, |state: &mut State, _tx| {
            state.command_open = false;
            state.command_query.replace_text("");
        })
        .child(
            el().key("command-topline")
                .w_full()
                .h(1.0)
                .fill(t.panel_border),
        )
        .child(search)
        .child(divider)
        .child(body);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .center()
        .child(dialog)
}
