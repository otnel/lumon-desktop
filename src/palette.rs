//! Command palette — titlebar capsule trigger + `Ctrl K` search surface.
//!
//! Opened from the titlebar (`command_button`) and mounted by the shell over
//! the workspace (`command_palette`). Results are grouped in fixed order —
//! Acciones, Categorías, Negocios, Productos — filtered by a plain
//! case-insensitive `contains` against the query and capped at 12 rows.
//! Catalog entries come from `src/catalog.rs`. Every action closes
//! the palette and clears the query.

use rune::{Align, El, Icon, ScrollSpec, col, icon, row, text, text_input};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::{
    BAG_ICON, COMMAND_ICON, HEART_ICON, HOME_ICON, MAP_PIN_ICON, ORDERS_ICON, PRODUCTS_ICON,
    SEARCH_ICON, SETTINGS_ICON, STORE_ICON, TAG_ICON, USER_ICON,
};
use crate::shop::{Flow, ProductView};
use crate::theme::{self, Tokens};
use crate::view::interactive;

const MAX_RESULTS: usize = 12;

/// Titlebar capsule that opens the command palette.
pub fn command_button(_s: &State, t: &Tokens) -> El {
    interactive(
        row().key("command-open")
            .role("button")
            .label("Abrir buscador de comandos")
            .help("Buscar y comandos")
            .help_keys(["Ctrl", "K"])
            .focusable(true)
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
            .child(icon(&COMMAND_ICON, 14.0).color(t.text_secondary))
            .child(text("Buscar…").font(theme::CAPTION).color(t.text_secondary))
            .child(
                row().key("command-keycap")
                    .h(18.0)
                    .px(6.0)
                    .radius(6.0)
                    .center_y()
                    .fill(t.control_strong)
                    .child(text("Ctrl K").font(theme::CHIP_SUB).color(t.text_secondary)),
            ),
    )
}

/// One result row (`cmd-{n}`): executes its action, then closes the palette and
/// clears the query. Returns `None` once the 12-row cap is reached.
fn result_row(
    cursor: &mut usize,
    glyph: &'static Icon,
    label: String,
    hint: String,
    t: &Tokens,
    action: impl Fn(&mut State) + 'static,
) -> Option<El> {
    if *cursor >= MAX_RESULTS {
        return None;
    }
    let idx = *cursor;
    *cursor += 1;
    Some(interactive(
        row().key(format!("cmd-{idx}"))
            .role("button")
            .label(label.clone())
            .focusable(true)
            .w_full()
            .h(40.0)
            .px(10.0)
            .radius(10.0)
            .center_y()
            .gap(10.0)
            .fill(t.panel)
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| {
                action(state);
                state.command_open = false;
                state.command_query.replace_text("");
            })
            .child(icon(glyph, 15.0).color(t.accent_text))
            .child(
                text(label)
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(text(hint).font(theme::CAPTION).color(t.text_secondary)),
    ))
}

/// Appends a labelled group column only when it has visible rows.
fn add_group(mut parent: El, key: &str, title: &str, rows: Vec<El>, t: &Tokens) -> El {
    if rows.is_empty() {
        return parent;
    }
    let mut group = col()
        .key(format!("cmd-group-{key}"))
        .w_full()
        .gap(2.0)
        .child(
            row().key("cmd-group-label")
                .w_full()
                .px(10.0)
                .pt(8.0)
                .pb(2.0)
                .child(
                    text(title.to_string())
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                ),
        );
    for child in rows {
        group = group.child(child);
    }
    parent = parent.child(group);
    parent
}

/// Command palette modal: search field + grouped results over a modal scrim.
pub fn command_palette(s: &State, t: &Tokens) -> El {
    let query = s.command_query.text.trim().to_lowercase();
    let mut cursor = 0usize;

    // Acciones — Cliente navigation + global shell actions.
    let mut action_rows: Vec<El> = Vec::new();
    let nav: [(&'static str, usize, &'static Icon); 4] = [
        ("Ir a Inicio", 0, &HOME_ICON),
        ("Ir a Pedidos", 1, &ORDERS_ICON),
        ("Ir a Favoritos", 2, &HEART_ICON),
        ("Ir a Ajustes", 3, &SETTINGS_ICON),
    ];
    for (label, target, glyph) in nav {
        if !label.to_lowercase().contains(&query) {
            continue;
        }
        if let Some(el) = result_row(
            &mut cursor,
            glyph,
            label.to_string(),
            "Cliente".to_string(),
            t,
            move |state: &mut State| state.selected = target,
        ) {
            action_rows.push(el);
        }
    }
    if "abrir carrito".contains(&query) {
        if let Some(el) = result_row(
            &mut cursor,
            &BAG_ICON,
            "Abrir carrito".to_string(),
            "Cliente".to_string(),
            t,
            |state: &mut State| state.flow = Some(Flow::default()),
        ) {
            action_rows.push(el);
        }
    }
    if "cambiar ubicación".contains(&query) {
        if let Some(el) = result_row(
            &mut cursor,
            &MAP_PIN_ICON,
            "Cambiar ubicación".to_string(),
            "Ubicación".to_string(),
            t,
            |state: &mut State| state.location_modal = true,
        ) {
            action_rows.push(el);
        }
    }
    if "cambiar perfil".contains(&query) {
        if let Some(el) = result_row(
            &mut cursor,
            &USER_ICON,
            "Cambiar perfil".to_string(),
            "Perfil".to_string(),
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
        ) {
            action_rows.push(el);
        }
    }

    // Categorías — product categories derived from the real catalog.
    let mut category_rows: Vec<El> = Vec::new();
    for (idx, (name, count, _)) in home::product_categories().into_iter().enumerate() {
        if !name.to_lowercase().contains(&query) {
            continue;
        }
        let hint = match count {
            1 => "1 producto".to_string(),
            n => format!("{n} productos"),
        };
        if let Some(el) = result_row(
            &mut cursor,
            &TAG_ICON,
            name,
            hint,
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

    // Negocios — bundled businesses.
    let mut business_rows: Vec<El> = Vec::new();
    for (idx, business) in catalog::BUSINESSES.iter().enumerate() {
        if !business.name.to_lowercase().contains(&query) {
            continue;
        }
        if let Some(el) = result_row(
            &mut cursor,
            &STORE_ICON,
            business.name.to_string(),
            business.category.to_string(),
            t,
            move |state: &mut State| {
                state.selected = 0;
                state.business_filter = Some(idx);
            },
        ) {
            business_rows.push(el);
        }
    }

    // Productos — match by product name or business name.
    let mut product_rows: Vec<El> = Vec::new();
    for (idx, product) in catalog::PRODUCTS.iter().enumerate() {
        let hit = product.name.to_lowercase().contains(&query)
            || product.business.to_lowercase().contains(&query);
        if !hit {
            continue;
        }
        if let Some(el) = result_row(
            &mut cursor,
            &PRODUCTS_ICON,
            product.name.to_string(),
            product.business.to_string(),
            t,
            move |state: &mut State| {
                state.product_view = Some(ProductView::new(idx));
            },
        ) {
            product_rows.push(el);
        }
    }

    let mut results = col()
        .key("command-results")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .gap(2.0)
        .px(10.0)
        .pb(10.0);
    if cursor == 0 {
        results = results.child(
            col().key("command-empty")
                .w_full()
                .py(20.0)
                .center()
                .child(
                    text("Sin resultados")
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                ),
        );
    } else {
        results = add_group(results, "acciones", "Acciones", action_rows, t);
        results = add_group(results, "categorias", "Categorías", category_rows, t);
        results = add_group(results, "negocios", "Negocios", business_rows, t);
        results = add_group(results, "productos", "Productos", product_rows, t);
    }

    let search = row()
        .key("command-search")
        .w_full()
        .h(56.0)
        .px(16.0)
        .gap(10.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 18.0).color(t.accent_text))
        .child(
            text_input(&s.command_query, theme::BODY)
                .key("command-input")
                .label("Buscar comandos")
                .placeholder("Ir a, categorías, productos, negocios…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(38.0)
                .on_edit(|state: &mut State| &mut state.command_query),
        );

    let dialog = col()
        .key("command-dialog")
        .role("dialog")
        .label("Buscador de comandos")
        .w(620.0)
        .h(460.0)
        .radius(20.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| {
            state.command_open = false;
            state.command_query.replace_text("");
        })
        .child(search)
        .child(results);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.scrim)
        .items_start()
        .justify_center()
        .pt(80.0)
        .child(dialog)
}
