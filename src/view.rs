//! View function for the Lumon desktop shell.
//! Under `rune dev`, edits to function bodies in this file patch live without restarting.
//!
//! Layout: borderless global titlebar + persistent collapsible sidebar on the base
//! canvas + floating workspace panels (island / bento layout, ~40/40 when the
//! temporary customer↔courier chat is open) separated by a gap that reveals the
//! canvas. Depth is tonal only — no drop shadows. Interactive controls spring on
//! press/hover (SNAPPY, 60–120 Hz), sidebar collapse and panel fades are timed
//! ease-out curves.

use rune::tok::motion;
use rune::{Align, Curve, Cx, Easing, El, Icon, Transition, col, el, icon, row, spacer, text, text_input};

use crate::State;
use crate::home;
use crate::palette;
use crate::roles;
use crate::settings;
use crate::shop;
use crate::toasts;
use crate::icons::{
    ACTIVITY_ICON, BEACON, CHAT_ICON, CHEVRON_RIGHT_ICON, CUSTOMERS_ICON, HEART_ICON, HOME_ICON,
    ORDERS_ICON, PRODUCTS_ICON, SETTINGS_ICON, SIDEBAR_ICON, STORE_ICON, USER_ICON,
};
use crate::theme::{self, Tokens};
use crate::Role;

struct NavItem {
    label: &'static str,
    blurb: &'static str,
    icon: &'static Icon,
}

// Each profile has its own navigation and content. Never mix them.
const CLIENTE_NAV: &[NavItem] = &[
    NavItem { label: "Inicio", blurb: "Punto de partida de tu espacio de trabajo.", icon: &HOME_ICON },
    NavItem { label: "Pedidos", blurb: "Tus pedidos y entregas en curso.", icon: &ORDERS_ICON },
    NavItem { label: "Favoritos", blurb: "Productos que guardaste.", icon: &HEART_ICON },
    NavItem { label: "Ajustes", blurb: "Preferencias de la aplicación.", icon: &SETTINGS_ICON },
];

const COURIER_ADMIN_NAV: &[NavItem] = &[
    NavItem { label: "Panel", blurb: "Monitoreo del grupo de couriers.", icon: &ACTIVITY_ICON },
    NavItem { label: "Couriers", blurb: "Estado y ubicación de tu grupo.", icon: &CUSTOMERS_ICON },
    NavItem { label: "Entregas", blurb: "Entregas activas del turno.", icon: &PRODUCTS_ICON },
    NavItem { label: "Ajustes", blurb: "Preferencias de la aplicación.", icon: &SETTINGS_ICON },
];

const NEGOCIO_NAV: &[NavItem] = &[
    NavItem { label: "Panel", blurb: "Resumen de ventas y pedidos del negocio.", icon: &STORE_ICON },
    NavItem { label: "Pedidos", blurb: "Pedidos entrantes y en preparación.", icon: &ORDERS_ICON },
    NavItem { label: "Productos", blurb: "Catálogo y disponibilidad.", icon: &PRODUCTS_ICON },
    NavItem { label: "Clientes", blurb: "Personas y negocios que compran.", icon: &CUSTOMERS_ICON },
    NavItem { label: "Ajustes", blurb: "Preferencias del negocio.", icon: &SETTINGS_ICON },
];

fn nav_for(role: Role) -> &'static [NavItem] {
    match role {
        Role::Cliente => CLIENTE_NAV,
        Role::CourierAdmin => COURIER_ADMIN_NAV,
        Role::Negocio => NEGOCIO_NAV,
    }
}

/// Left-panel capsule tabs (sections other than Home).
const LEFT_TABS: &[&str] = &["Resumen", "Actividad"];

pub const TITLEBAR_H: f32 = 40.0;
const SIDEBAR_RATIO: f32 = 0.20;
const SIDEBAR_PAD: f32 = 10.0;
const PANEL_PAD: f32 = 14.0;
const PANEL_GAP: f32 = 10.0;
const OUTER_PAD: f32 = 12.0;
const PANEL_RADIUS: f32 = 16.0;

/// Shared motion for controls: SNAPPY spring for colour/state, fast timed ease-out
/// on press. No delayed hover curves, no whole-control scale — keeps pointer
/// tracking crisp and avoids re-layout wobble while moving across a list.
pub(crate) fn interactive(e: El) -> El {
    e.motion(motion::SNAPPY).press_motion(
        Curve::tween(0.05, Easing::EASE_OUT),
        Curve::tween(0.09, Easing::EASE_OUT),
    )
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // Appearance axis: System follows the OS, Light/Dark force the palette.
    let dark = match s.appearance {
        theme::Appearance::System => cx.system_dark(),
        theme::Appearance::Light => false,
        theme::Appearance::Dark => true,
    };
    let t = theme::tokens(dark, s.theme_style);
    let insets = cx.chrome_insets();
    cx.caption_color(t.text);

    let window_w = cx.window_width();
    let sidebar_w = if s.sidebar_open {
        (window_w * SIDEBAR_RATIO).clamp(220.0, 320.0)
    } else {
        0.0
    };

    // The temporary customer↔courier chat opens automatically and only while an
    // active order exists; otherwise the workspace panel takes the full width.
    let mut panels = row()
        .key("panels")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(PANEL_GAP)
        .pl(if s.sidebar_open { 0.0 } else { OUTER_PAD })
        .pr(OUTER_PAD)
        .pb(OUTER_PAD)
        .child(left_panel(s, &t));
    if s.role == Role::Cliente && s.active_order.is_some() {
        panels = panels.child(right_panel(s, &t));
    }

    let mut root = col()
        .key("window")
        .w_full()
        .h_full()
        .fill(t.canvas)
        .child(titlebar(s, &t, insets.leading, insets.trailing))
        .child(
            row()
                .key("workspace")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(t.canvas)
                .child(sidebar(s, &t, sidebar_w))
                .child(panels),
        );
    // Cliente commerce/location modals only exist in the Cliente shell.
    if s.role == Role::Cliente && s.product_view.is_some() {
        root = root.child(shop::product_modal(s, &t));
    }
    if s.role == Role::Cliente && s.flow.is_some() {
        root = root.child(shop::checkout_modal(s, &t));
    }
    if s.role == Role::Cliente && s.location_modal {
        root = root.child(crate::location::location_modal(s, &t));
    }
    // Command palette sits above every other modal; toasts above everything.
    if s.command_open {
        root = root.child(palette::command_palette(s, &t));
    }
    root = root.child(toasts::view(s, &t));
    root
}

/// Borderless, divider-free global titlebar: sidebar toggle at the far left, native
/// window controls at the far right (drawn by Rune over the trailing chrome inset).
fn titlebar(s: &State, t: &Tokens, leading: f32, trailing: f32) -> El {
    let toggle_label = if s.sidebar_open {
        "Ocultar barra lateral"
    } else {
        "Mostrar barra lateral"
    };
    let toggle = interactive(
        el().key("sidebar-toggle")
            .role("button")
            .label(toggle_label)
            .help(toggle_label)
            .focusable(true)
            .no_window_drag()
            .size(28.0, 28.0)
            .radius(8.0)
            .center()
            .fill(t.canvas)
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.sidebar_open = !state.sidebar_open)
            .child(icon(&SIDEBAR_ICON, 16.0).color(t.text_secondary)),
    );

    let mut bar = row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_H)
        .pl(leading.max(SIDEBAR_PAD))
        .pr(trailing.max(OUTER_PAD))
        .gap(8.0)
        .center_y()
        .window_drag()
        .child(toggle);
    if s.role == Role::Cliente {
        bar = bar
            .child(spacer())
            .child(palette::command_button(s, t))
            .child(shop::cart_button(s, t));
    }
    bar
}

/// Persistent collapsible sidebar (~20% width) sitting directly on the base canvas:
/// no card surface, no border, no divider. Navigation pills + profile chip at the
/// bottom-left corner.
fn sidebar(s: &State, t: &Tokens, width: f32) -> El {
    let nav_items = nav_for(s.role);
    let mut nav = col().key("nav-list").w_full().gap(2.0);
    for (idx, item) in nav_items.iter().enumerate() {
        let active = s.selected == idx;
        let fg = if active { t.accent_text } else { t.text_secondary };
        nav = nav.child(interactive(
            row().key(format!("nav-{idx}"))
                .role("button")
                .label(item.label)
                .checked(active)
                .focusable(true)
                .w_full()
                .h(36.0)
                .px(10.0)
                .gap(10.0)
                .radius(10.0)
                .center_y()
                .fill(if active { t.accent_soft } else { t.canvas })
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.selected = idx)
                .child(icon(item.icon, 17.0).color(fg))
                .child(text(item.label).font(theme::NAV_LABEL).color(fg)),
        ));
    }

    let profile = interactive(
        row().key("profile-chip")
            .role("button")
            .label("Perfil y ajustes")
            .focusable(true)
            .w_full()
            .h(48.0)
            .px(8.0)
            .gap(10.0)
            .radius(24.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                // Pre-auth profile switch: roles are separate shells, so reset
                // per-role selection and drafts when cycling profiles.
                state.role = state.role.next();
                state.selected = 0;
                state.left_tab = 0;
                state.search.replace_text("");
                state.draft.replace_text("");
            })
            .child(
                el().size(32.0, 32.0)
                    .radius(16.0)
                    .fill(t.accent_soft)
                    .center()
                    .child(icon(&USER_ICON, 16.0).color(t.accent_text)),
            )
            .child(
                col().grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(text(s.role.label()).font(theme::CHIP_TITLE).color(t.text))
                    .child(text("Cambiar perfil").font(theme::CHIP_SUB).color(t.text_secondary)),
            )
            .child(icon(&CHEVRON_RIGHT_ICON, 14.0).color(t.text_secondary)),
    );

    col()
        .key("sidebar")
        .w(width)
        .h_full()
        .min_w(0.0)
        .clip_x()
        .child(
            col()
                .key("sidebar-inner")
                .w_full()
                .h_full()
                .min_w(0.0)
                .px(SIDEBAR_PAD)
                .pt(4.0)
                .pb(SIDEBAR_PAD)
                .gap(2.0)
                .child(nav)
                .child(spacer())
                .child(profile),
        )
}

pub(crate) fn panel_shell(key: &'static str, t: &Tokens) -> El {
    col()
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .radius(PANEL_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .padding(PANEL_PAD)
        .gap(12.0)
}

fn left_panel(s: &State, t: &Tokens) -> El {
    if s.selected == 0 {
        return match s.role {
            Role::Cliente => home::home_panel(s, t),
            Role::Negocio => roles::negocio_panel(s, t),
            Role::CourierAdmin => roles::courier_admin_panel(s, t),
        };
    }
    if s.role == Role::Cliente && s.selected == 1 {
        return shop::orders_panel(s, t);
    }
    if s.role == Role::Cliente && s.selected == 2 {
        return home::favorites_panel(s, t);
    }
    if s.role == Role::Cliente && s.selected == 3 {
        return settings::settings_panel(s, t);
    }

    let nav_items = nav_for(s.role);
    let selected = s.selected.min(nav_items.len() - 1);
    let section = &nav_items[selected];

    let mut tabs = row()
        .key("left-tabs")
        .self_start()
        .h(34.0)
        .padding(3.0)
        .gap(2.0)
        .radius(17.0)
        .fill(t.control);
    for (idx, label) in LEFT_TABS.iter().enumerate() {
        let active = s.left_tab == idx;
        tabs = tabs.child(interactive(
            row().key(format!("left-tab-{idx}"))
                .role("tab")
                .label(*label)
                .checked(active)
                .focusable(true)
                .h(28.0)
                .px(14.0)
                .radius(14.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.left_tab = idx)
                .child(text(*label).font(theme::TAB_LABEL).color(if active {
                    t.on_accent
                } else {
                    t.text_secondary
                })),
        ));
    }

    let (title, body) = if s.left_tab == 0 {
        (section.label, section.blurb)
    } else {
        ("Sin actividad", "La actividad de tu espacio aparecerá aquí.")
    };

    panel_shell("panel-left", t).child(tabs).child(
        col()
            .key(format!("left-content-{}", s.left_tab))
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .center()
            .gap(8.0)
            .transition(Transition::opacity())
            .transition_motion(
                Curve::tween(0.16, Easing::EASE_OUT),
                Curve::tween(0.12, Easing::EASE_OUT),
            )
            .child(icon(&BEACON, 44.0).color(t.brand))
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
                    .max_w(340.0)
                    .wrap()
                    .align(Align::Center),
            ),
    )
}

fn right_panel(s: &State, t: &Tokens) -> El {
    let status_pill = row()
        .key("chat-status")
        .role("status")
        .label("Chat temporal entre cliente y courier")
        .h(28.0)
        .px(12.0)
        .radius(14.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text("Cliente ↔ Courier")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );

    let header = row()
        .key("right-header")
        .w_full()
        .h(34.0)
        .center_y()
        .justify_between()
        .child(text("Chat temporal").font(theme::PANEL_TITLE).color(t.text))
        .child(status_pill);

    let empty = col()
        .key("right-content")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .center()
        .gap(8.0)
        .child(icon(&CHAT_ICON, 34.0).color(t.brand))
        .child(
            text("Sin mensajes todavía")
                .font(theme::PANEL_TITLE)
                .color(t.text)
                .align(Align::Center),
        )
        .child(
            text("Mensajes temporales entre cliente y courier durante la entrega.")
                .font(theme::BODY)
                .color(t.text_secondary)
                .max_w(360.0)
                .wrap()
                .align(Align::Center),
        );

    let input = row()
        .key("composer")
        .w_full()
        .h(46.0)
        .radius(23.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .pl(16.0)
        .pr(16.0)
        .center_y()
        .child(
            text_input(&s.draft, theme::BODY)
                .key("draft")
                .label("Mensaje para el chat temporal")
                .placeholder("Escribe un mensaje…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(38.0)
                .on_edit(|state: &mut State| &mut state.draft),
        );

    panel_shell("panel-right", t)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.18, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .child(header)
        .child(empty)
        .child(input)
}
