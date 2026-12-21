//! Ajustes (Cliente) — theme, profile, session, shortcuts and data notes.
//!
//! Session-local preferences only: no account is connected yet. Cards use the
//! nested-control tone (`t.control`) with a 1px hairline and radius 14; pills
//! share the SNAPPY press/hover motion used across the shell.

use rune::{El, Icon, ScrollSpec, col, el, icon, row, text};

use crate::catalog;
use crate::home;
use crate::icons::{
    COMMAND_ICON, INFO_ICON, REPEAT_ICON, SHIELD_ICON, SLIDERS_ICON, TRASH_ICON, USER_ICON,
};
use crate::theme::{self, Appearance, ThemeStyle, Tokens};
use crate::toasts;
use crate::view::{interactive, panel_shell};
use crate::State;

/// Cliente Ajustes panel: header + scrollable cards for Tema, Perfil, Sesión,
/// Atajos and Datos y mapa.
pub fn settings_panel(s: &State, t: &Tokens) -> El {
    let scroll = col()
        .key("settings-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(16.0)
        .child(
            col()
                .key("settings-header")
                .w_full()
                .gap(2.0)
                .child(text("Ajustes").font(theme::SECTION_TITLE).color(t.text))
                .child(
                    text("Sesión local · sin cuenta conectada")
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                ),
        )
        .child(theme_card(s, t))
        .child(profile_card(s, t))
        .child(session_card(t))
        .child(shortcuts_card(t))
        .child(data_card(t));

    panel_shell("panel-left", t).child(scroll)
}

fn card(key: &'static str, t: &Tokens) -> El {
    col()
        .key(key)
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
}

fn card_header(key: &'static str, glyph: &'static Icon, title: &'static str, t: &Tokens) -> El {
    row()
        .key(key)
        .w_full()
        .center_y()
        .gap(8.0)
        .child(icon(glyph, 15.0).color(t.text_secondary))
        .child(text(title).font(theme::PANEL_TITLE).color(t.text))
}

fn option_pill(
    key: &'static str,
    label: &'static str,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row().key(key)
            .role("button")
            .label(label)
            .checked(selected)
            .focusable(true)
            .h(32.0)
            .px(14.0)
            .radius(16.0)
            .center_y()
            .fill(if selected { t.accent } else { t.control })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected { t.accent_hover } else { t.control_strong })
            .on_press(on_press)
            .child(
                text(label)
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.on_accent } else { t.text }),
            ),
    )
}

fn theme_card(s: &State, t: &Tokens) -> El {
    card("settings-theme-card", t)
        .child(card_header("settings-theme-head", &SLIDERS_ICON, "Tema", t))
        .child(text("Estilo de tema").font(theme::CARD_TITLE).color(t.text))
        .child(
            row()
                .key("theme-style-pills")
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(option_pill(
                    "theme-mono",
                    "Monocromo",
                    s.theme_style == ThemeStyle::Mono,
                    t,
                    |state: &mut State| state.theme_style = ThemeStyle::Mono,
                ))
                .child(option_pill(
                    "theme-color",
                    "Color",
                    s.theme_style == ThemeStyle::Color,
                    t,
                    |state: &mut State| state.theme_style = ThemeStyle::Color,
                )),
        )
        .child(text("Apariencia").font(theme::CARD_TITLE).color(t.text))
        .child(
            row()
                .key("appearance-pills")
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(option_pill(
                    "appearance-system",
                    "Sistema",
                    s.appearance == Appearance::System,
                    t,
                    |state: &mut State| state.appearance = Appearance::System,
                ))
                .child(option_pill(
                    "appearance-light",
                    "Claro",
                    s.appearance == Appearance::Light,
                    t,
                    |state: &mut State| state.appearance = Appearance::Light,
                ))
                .child(option_pill(
                    "appearance-dark",
                    "Oscuro",
                    s.appearance == Appearance::Dark,
                    t,
                    |state: &mut State| state.appearance = Appearance::Dark,
                )),
        )
        .child(
            text("Monocromo es el tema principal (oscuro y blanco); Color agrega el acento LUMON.")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        )
}

fn profile_card(s: &State, t: &Tokens) -> El {
    card("settings-profile-card", t)
        .child(card_header("settings-profile-head", &USER_ICON, "Perfil", t))
        .child(
            row()
                .key("settings-profile-row")
                .w_full()
                .center_y()
                .gap(12.0)
                .child(
                    el().key("settings-avatar")
                        .size(40.0, 40.0)
                        .radius(20.0)
                        .fill(t.accent_soft)
                        .center()
                        .child(icon(&USER_ICON, 18.0).color(t.accent_text)),
                )
                .child(
                    col().grow(1.0).min_w(0.0).gap(1.0)
                        .child(text(s.role.label()).font(theme::CARD_TITLE).color(t.text))
                        .child(
                            text("Cambiar perfil")
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                )
                .child(interactive(
                    row().key("settings-role")
                        .role("button")
                        .label("Cambiar perfil")
                        .focusable(true)
                        .h(32.0)
                        .px(12.0)
                        .gap(6.0)
                        .radius(16.0)
                        .center_y()
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .hover(t.hover)
                        .press(t.press)
                        .hover_fill(t.control_strong)
                        .on_press(|state: &mut State| {
                            // Profiles are separate shells: reset selection and
                            // drafts when cycling roles, exactly like the chip.
                            state.role = state.role.next();
                            state.selected = 0;
                            state.left_tab = 0;
                            state.search.replace_text("");
                            state.draft.replace_text("");
                        })
                        .child(icon(&REPEAT_ICON, 14.0).color(t.text))
                        .child(text("Cambiar").font(theme::TAB_LABEL).color(t.text)),
                )),
        )
}

fn action_row(key: &'static str, label: &'static str, button: El, t: &Tokens) -> El {
    row()
        .key(key)
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(text(label).font(theme::CARD_TITLE).color(t.text))
        .child(button)
}

fn action_pill(
    key: &'static str,
    short: &'static str,
    a11y: &'static str,
    glyph: &'static Icon,
    fg: rune::Color,
    t: &Tokens,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    interactive(
        row().key(key)
            .role("button")
            .label(a11y)
            .focusable(true)
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .radius(15.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(on_press)
            .child(icon(glyph, 14.0).color(fg))
            .child(text(short).font(theme::TAB_LABEL).color(fg)),
    )
}

fn session_card(t: &Tokens) -> El {
    card("settings-session-card", t)
        .child(card_header("settings-session-head", &SHIELD_ICON, "Sesión", t))
        .child(action_row(
            "settings-session-filters",
            "Restablecer filtros",
            action_pill(
                "settings-reset-filters",
                "Restablecer",
                "Restablecer filtros",
                &SLIDERS_ICON,
                t.text,
                t,
                |state: &mut State, _tx: &mut rune::Tx| {
                    state.search.replace_text("");
                    state.category = 0;
                    state.business_filter = None;
                    state.sort = 0;
                },
            ),
            t,
        ))
        .child(action_row(
            "settings-session-cart",
            "Limpiar carrito",
            action_pill(
                "settings-clear-cart",
                "Limpiar",
                "Limpiar carrito",
                &TRASH_ICON,
                t.text,
                t,
                |state: &mut State, _tx: &mut rune::Tx| {
                    state.cart.clear();
                },
            ),
            t,
        ))
        .child(action_row(
            "settings-session-data",
            "Borrar datos de sesión",
            action_pill(
                "settings-clear-session",
                "Borrar",
                "Borrar datos de sesión",
                &TRASH_ICON,
                t.danger,
                t,
                |state: &mut State, tx: &mut rune::Tx| {
                    state.cart.clear();
                    state.favorites.clear();
                    state.orders.clear();
                    state.active_order = None;
                    state.product_view = None;
                    state.flow = None;
                    state.toasts.clear();
                    toasts::push(state, tx, "Datos de sesión borrados", toasts::ToastKind::Info);
                },
            ),
            t,
        ))
}

fn keycap(label: &'static str, t: &Tokens) -> El {
    row()
        .key(format!("keycap-{label}"))
        .h(22.0)
        .px(7.0)
        .radius(6.0)
        .center_y()
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text_secondary))
}

fn shortcut_row(label: &'static str, keys: &[&'static str], t: &Tokens) -> El {
    let mut keycaps = row().key("shortcut-keys").center_y().gap(4.0);
    for key in keys {
        keycaps = keycaps.child(keycap(key, t));
    }
    row()
        .key(format!("shortcut-{label}"))
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(text(label).font(theme::CARD_TITLE).color(t.text))
        .child(keycaps)
}

fn shortcuts_card(t: &Tokens) -> El {
    card("settings-shortcuts-card", t)
        .child(card_header("settings-shortcuts-head", &COMMAND_ICON, "Atajos", t))
        .child(shortcut_row("Buscar y comandos", &["Ctrl", "K"], t))
        .child(shortcut_row("Cerrar ventanas", &["Esc"], t))
        .child(shortcut_row("Navegar", &["Tab"], t))
}

fn data_card(t: &Tokens) -> El {
    card("settings-data-card", t)
        .child(card_header("settings-data-head", &INFO_ICON, "Datos y mapa", t))
        .child(
            text(format!(
                "{} productos · {} categorías · {} negocios · catálogo local",
                catalog::PRODUCTS.len(),
                home::product_categories().len(),
                catalog::BUSINESSES.len()
            ))
            .font(theme::CAPTION)
            .color(t.text_secondary)
            .wrap(),
        )
        .child(
            text("Mapa © OpenStreetMap contributors · tiles z14 Limón")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(
            text("Rune @ 705c9571 · Lumon Desktop v0.1.0")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
        )
}
