//! Command deck — titlebar capsule trigger + `Ctrl K` search surface.
//!
//! Opened from the titlebar (`command_button`) and mounted by the shell over
//! the workspace (`command_palette`). A 640×520 dialog: 60 px search header
//! with an Esc keycap, then a scrolling list grouped in fixed order —
//! ACCIONES, CATEGORÍAS, NEGOCIOS, PRODUCTOS — with count badges, filtered by
//! a plain case-insensitive `contains` against the query and capped at 12
//! rows. Catalog groups appear once a query is typed, and only in the Cliente
//! profile; catalog entries come from `src/catalog.rs`. Every action updates
//! state, closes the deck and clears the query.

use std::rc::Rc;

use rune::{
    Align, Curve, Easing, El, Icon, ScrollSpec, Transition, col, el, icon, row, spacer, text,
    text_input,
};

use crate::catalog;
use crate::home;
use crate::icons::{
    ACTIVITY_ICON, ARROW_RIGHT_ICON, BAG_ICON, CHEVRON_LEFT_ICON, CHEVRON_RIGHT_ICON, COMMAND_ICON, COMPASS_ICON,
    HEART_ICON, HOME_ICON, INFO_ICON, MAP_PIN_ICON, MOON_ICON, ORDERS_ICON, PALETTE_ICON,
    PRODUCTS_ICON, SEARCH_ICON, SETTINGS_ICON, STORE_ICON, SUN_ICON, TAG_ICON, USER_ICON, X_ICON,
};
use crate::shop::{Flow, ProductView};
use crate::theme::{self, Appearance, ThemeStyle, Tokens};
use crate::view::interactive;
use crate::{Role, State};

const MAX_RESULTS: usize = 12;

/// Human label for the current appearance axis in the deck caption.
fn appearance_label(a: Appearance) -> &'static str {
    match a {
        Appearance::System => "Sistema",
        Appearance::Light => "Clara",
        Appearance::Dark => "Oscura",
    }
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
            .focus_ring(1.5, 1.0, t.accent)
            .no_window_drag()
            .h(30.0)
            .px(10.0)
            .radius(15.0)
            .gap(6.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.command_open = true)
            .child(icon(&COMMAND_ICON, 15.0).color(t.accent_text))
            .child(
                text("Buscar o ir a…")
                    .font(theme::TAB_LABEL)
                    .color(t.text_secondary),
            )
            .child(
                row()
                    .key("command-keycap")
                    .h(18.0)
                    .px(6.0)
                    .radius(6.0)
                    .center_y()
                    .fill(t.control_strong)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .child(text("Ctrl K").font(theme::CHIP_SUB).color(t.text)),
            ),
    )
}

type RowAction = Rc<dyn Fn(&mut State)>;

/// One result row (`cmd-{n}`): icon in a 28 px accent-soft circle, label,
/// secondary caption and a muted trailing arrow. Executes its action, then
/// closes the deck and clears the query. The first visible row is also kept in
/// `primary` so Return in the search field can run it. Returns `None` once the
/// 12-row cap is reached.
fn result_row(
    cursor: &mut usize,
    primary: &mut Option<RowAction>,
    glyph: &'static Icon,
    label: String,
    caption: String,
    t: &Tokens,
    action: impl Fn(&mut State) + 'static,
) -> Option<El> {
    if *cursor >= MAX_RESULTS {
        return None;
    }
    let idx = *cursor;
    *cursor += 1;
    let a11y_label = format!("{label}, {caption}");
    let run: RowAction = Rc::new(move |state: &mut State| {
        action(state);
        state.command_open = false;
        state.command_query.replace_text("");
    });
    if idx == 0 {
        *primary = Some(Rc::clone(&run));
    }
    let press_run = Rc::clone(&run);
    Some(interactive(
        row()
            .key(format!("cmd-{idx}"))
            .role("button")
            .label(a11y_label)
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.accent)
            .focus_fill(t.control)
            .w_full()
            .h(44.0)
            .px(12.0)
            .radius(12.0)
            .center_y()
            .gap(10.0)
            .fill(t.panel)
            .hover_fill(t.control)
            .hover(t.hover)
            .press(t.press)
            .hover_group()
            .on_press(move |state: &mut State| press_run(state))
            .child(
                el().size(28.0, 28.0)
                    .radius(14.0)
                    .fill(t.accent_soft)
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

#[allow(clippy::too_many_arguments)]
fn push_action(
    cursor: &mut usize,
    primary: &mut Option<RowAction>,
    rows: &mut Vec<El>,
    glyph: &'static Icon,
    label: &str,
    caption: &str,
    t: &Tokens,
    action: impl Fn(&mut State) + 'static,
) {
    if let Some(el) = result_row(
        cursor,
        primary,
        glyph,
        label.to_string(),
        caption.to_string(),
        t,
        action,
    ) {
        rows.push(el);
    }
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

/// Command deck modal: 60 px search header + Esc keycap over a scrolling,
/// grouped result list, mounted on a modal scrim.
pub fn command_palette(s: &State, t: &Tokens) -> El {
    let query = s.command_query.text.trim().to_lowercase();
    let mut cursor = 0usize;
    let mut primary: Option<RowAction> = None;

    // ACCIONES — navigation + global shell actions. Cliente nav slots:
    // 0 Inicio, 1 Explorar, 2 Pedidos, 3 Favoritos, 4 Ajustes. Cliente-only
    // rows and catalog groups stay out of the Negocio and Courier admin shells.
    let mut action_rows: Vec<El> = Vec::new();
    if s.role == Role::Cliente {
        let nav: [(&'static str, usize, &'static Icon); 5] = [
            ("Ir a Inicio", 0, &HOME_ICON),
            ("Ir a Explorar", 1, &COMPASS_ICON),
            ("Ir a Pedidos", 2, &ORDERS_ICON),
            ("Ir a Favoritos", 3, &HEART_ICON),
            ("Ir a Ajustes", 4, &SETTINGS_ICON),
        ];
        for (label, target, glyph) in nav {
            if !label.to_lowercase().contains(&query) {
                continue;
            }
            push_action(
                &mut cursor,
                &mut primary,
                &mut action_rows,
                glyph,
                label,
                "Cliente",
                t,
                move |state: &mut State| state.selected = target,
            );
        }
        if "abrir carrito".contains(&query) {
            push_action(
                &mut cursor,
                &mut primary,
                &mut action_rows,
                &BAG_ICON,
                "Abrir carrito",
                "Cliente",
                t,
                |state: &mut State| state.flow = Some(Flow::default()),
            );
        }
        if "cambiar ubicación ubicacion".contains(&query) {
            push_action(
                &mut cursor,
                &mut primary,
                &mut action_rows,
                &MAP_PIN_ICON,
                "Cambiar ubicación",
                "Ubicación",
                t,
                |state: &mut State| state.location_modal = true,
            );
        }
        if "siguiente destacado hero carrusel".contains(&query) && query.len() >= 4 {
            push_action(
                &mut cursor,
                &mut primary,
                &mut action_rows,
                &CHEVRON_RIGHT_ICON,
                "Siguiente destacado",
                &format!("Inicio · {} / 3", (s.hero_slide % 3) + 1),
                t,
                |state: &mut State| {
                    state.selected = 0;
                    state.hero_slide = (state.hero_slide + 1) % 3;
                },
            );
        }
        if "anterior destacado hero carrusel".contains(&query) && query.len() >= 4 {
            push_action(
                &mut cursor,
                &mut primary,
                &mut action_rows,
                &CHEVRON_LEFT_ICON,
                "Anterior destacado",
                &format!("Inicio · {} / 3", (s.hero_slide % 3) + 1),
                t,
                |state: &mut State| {
                    state.selected = 0;
                    state.hero_slide = (state.hero_slide + 2) % 3;
                },
            );
        }
    }
    if "ver introducción introduccion guía guia".contains(&query) {
        push_action(
            &mut cursor,
            &mut primary,
            &mut action_rows,
            &INFO_ICON,
            "Ver introducción",
            "Guía rápida",
            t,
            |state: &mut State| state.onboarding = true,
        );
    }
    let theme_next = match s.theme_style {
        ThemeStyle::Mono => ThemeStyle::Color,
        ThemeStyle::Color => ThemeStyle::Mono,
    };
    if "cambiar tema a color monocromo".contains(&query) {
        let theme_label = match theme_next {
            ThemeStyle::Color => "Cambiar tema a Color",
            ThemeStyle::Mono => "Cambiar tema a Monocromo",
        };
        let theme_caption = format!("Tema actual: {}", s.theme_style.label());
        push_action(
            &mut cursor,
            &mut primary,
            &mut action_rows,
            &PALETTE_ICON,
            theme_label,
            &theme_caption,
            t,
            move |state: &mut State| state.theme_style = theme_next,
        );
    }
    // Resolve the active appearance from the tokens so Sistema follows the OS.
    let is_dark = t.canvas.luminance() < 0.5;
    let (appearance_glyph, appearance_action, appearance_next) = if is_dark {
        (&SUN_ICON, "Cambiar a apariencia clara", Appearance::Light)
    } else {
        (&MOON_ICON, "Cambiar a apariencia oscura", Appearance::Dark)
    };
    if "cambiar apariencia clara oscura".contains(&query) {
        let appearance_caption = format!("Apariencia actual: {}", appearance_label(s.appearance));
        push_action(
            &mut cursor,
            &mut primary,
            &mut action_rows,
            appearance_glyph,
            appearance_action,
            &appearance_caption,
            t,
            move |state: &mut State| state.appearance = appearance_next,
        );
    }
    if "reducir movimiento movimiento reducido animaciones".contains(&query) && query.len() >= 4 {
        let motion_caption = format!(
            "Movimiento actual: {}",
            if s.reduce_motion { "Reducido" } else { "Sistema" }
        );
        let motion_label = if s.reduce_motion {
            "Usar movimiento del sistema"
        } else {
            "Reducir movimiento"
        };
        push_action(
            &mut cursor,
            &mut primary,
            &mut action_rows,
            &ACTIVITY_ICON,
            motion_label,
            &motion_caption,
            t,
            |state: &mut State| state.reduce_motion = !state.reduce_motion,
        );
    }
    if "cambiar perfil".contains(&query) {
        push_action(
            &mut cursor,
            &mut primary,
            &mut action_rows,
            &USER_ICON,
            "Cambiar perfil",
            "Perfil",
            t,
            |state: &mut State| {
                // Pre-auth profile switch: roles are separate shells, so reset
                // per-role selection and drafts when cycling profiles.
                state.role = state.role.next();
                state.selected = 0;
                state.left_tab = 0;
                state.search.replace_text("");
                state.draft.replace_text("");
            },
        );
    }

    // CATEGORÍAS / NEGOCIOS / PRODUCTOS — catalog search, only while a query
    // is typed so the default deck is one complete ACCIONES group.
    let mut category_rows: Vec<El> = Vec::new();
    let mut business_rows: Vec<El> = Vec::new();
    let mut product_rows: Vec<El> = Vec::new();
    if s.role == Role::Cliente && !query.is_empty() {
        for (idx, (name, count, _)) in home::product_categories().into_iter().enumerate() {
            if !name.to_lowercase().contains(&query) {
                continue;
            }
            let caption = match count {
                1 => "1 producto".to_string(),
                n => format!("{n} productos"),
            };
            if let Some(el) = result_row(
                &mut cursor,
                &mut primary,
                &TAG_ICON,
                name,
                caption,
                t,
                move |state: &mut State| {
                    state.selected = 0;
                    state.category = idx + 1;
                    state.business_filter = None;
                },
            ) {
                category_rows.push(el);
            }
        }

        // NEGOCIOS — bundled businesses with real prep time and city.
        for (idx, business) in catalog::BUSINESSES.iter().enumerate() {
            if !business.name.to_lowercase().contains(&query) {
                continue;
            }
            let caption = format!("{} min · {}", business.prep_minutes, business.city);
            if let Some(el) = result_row(
                &mut cursor,
                &mut primary,
                &STORE_ICON,
                business.name.to_string(),
                caption,
                t,
                move |state: &mut State| {
                    state.selected = 0;
                    state.business_filter = Some(idx);
                },
            ) {
                business_rows.push(el);
            }
        }

        // PRODUCTOS — match by product name or business name.
        for (idx, product) in catalog::PRODUCTS.iter().enumerate() {
            let hit = product.name.to_lowercase().contains(&query)
                || product.business.to_lowercase().contains(&query);
            if !hit {
                continue;
            }
            let caption = format!(
                "{} · {}",
                home::format_price(product.price),
                product.business
            );
            if let Some(el) = result_row(
                &mut cursor,
                &mut primary,
                &PRODUCTS_ICON,
                product.name.to_string(),
                caption,
                t,
                move |state: &mut State| {
                    state.product_view = Some(ProductView::new(idx));
                },
            ) {
                product_rows.push(el);
            }
        }
    }

    let mut results = col()
        .key("command-results")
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
        let action_count = action_rows.len();
        let category_count = category_rows.len();
        let business_count = business_rows.len();
        let product_count = product_rows.len();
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

    let body = if cursor == 0 {
        col()
            .key("command-empty")
            .grow(1.0)
            .w_full()
            .center()
            .gap(8.0)
            .child(icon(&SEARCH_ICON, 34.0).color(t.text_secondary))
            .child(
                text("Sin resultados")
                    .font(theme::PANEL_TITLE)
                    .color(t.text),
            )
            .child(
                text("Prueba con otra palabra o elige una acción disponible.")
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .max_w(340.0)
                    .wrap()
                    .align(Align::Center),
            )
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
            .focus_ring(1.5, 1.0, t.accent)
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
        .px(18.0)
        .gap(12.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 18.0).color(t.accent_text))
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
                .focus_ring(1.5, 1.0, t.accent)
                .grow(1.0)
                .shrink()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.command_query)
                .on_submit(move |state: &mut State, _| {
                    if let Some(run) = &primary {
                        run(state);
                    }
                }),
        );
    if !query.is_empty() {
        search = search.child(interactive(
            el().key("command-clear")
                .role("button")
                .label("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(1.5, 1.0, t.accent)
                .size(26.0, 26.0)
                .radius(13.0)
                .center()
                .fill(t.control_strong)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| state.command_query.replace_text(""))
                .child(icon(&X_ICON, 13.0).color(t.text_secondary)),
        ));
    }
    search = search.child(esc);

    let divider = el()
        .key("command-divider")
        .w_full()
        .h(1.0)
        .fill(t.panel_border);

    let dialog = col()
        .key("command-dialog")
        .role("dialog")
        .label("Buscar y comandos")
        .w(640.0)
        .h(520.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .modal_tx(true, |state: &mut State, _tx| {
            state.command_open = false;
            state.command_query.replace_text("");
        })
        .child(search)
        .child(divider)
        .child(body);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.scrim)
        .center()
        .child(dialog)
}
