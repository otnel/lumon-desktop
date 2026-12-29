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
use rune::{Align, Curve, Cx, Easing, El, Icon, Transition, col, el, icon, row, spacer, text};

use crate::Role;
use crate::State;
use crate::chat;
use crate::explore;
use crate::home;
use crate::icons::{
    ACTIVITY_ICON, BEACON, CHAT_ICON, CHECK_ICON, CHEVRON_RIGHT_ICON, CLOCK_ICON, COMPASS_ICON,
    CUSTOMERS_ICON, DOWNLOAD_ICON, HEART_ICON, HOME_ICON, LOCK_ICON, MAIL_ICON, MAP_PIN_ICON,
    MAXIMIZE_ICON, MINUS_ICON, ORDERS_ICON, PRODUCTS_ICON, SETTINGS_ICON, SHIELD_ICON,
    SIDEBAR_ICON, STORE_ICON, TAG_ICON, USER_ICON, X_ICON,
};
use crate::notifications;
use crate::onboarding;
use crate::palette;
use crate::roles;
use crate::rune_fx::{self, AuroraSpec};
use crate::shop;
use crate::theme::{self, Tokens};
use crate::toasts;
use crate::tracking;

struct NavItem {
    label: &'static str,
    blurb: &'static str,
    icon: &'static Icon,
}

// Each profile has its own navigation and content. Never mix them.
const CLIENTE_NAV: &[NavItem] = &[
    NavItem {
        label: "Inicio",
        blurb: "Punto de partida de tu espacio de trabajo.",
        icon: &HOME_ICON,
    },
    NavItem {
        label: "Explorar",
        blurb: "Explora el catálogo completo.",
        icon: &COMPASS_ICON,
    },
    NavItem {
        label: "Pedidos",
        blurb: "Tus pedidos y entregas en curso.",
        icon: &ORDERS_ICON,
    },
    NavItem {
        label: "Favoritos",
        blurb: "Productos que guardaste.",
        icon: &HEART_ICON,
    },
    NavItem {
        label: "Ajustes",
        blurb: "Preferencias de la aplicación.",
        icon: &SETTINGS_ICON,
    },
];

const COURIER_ADMIN_NAV: &[NavItem] = &[
    NavItem {
        label: "Panel",
        blurb: "Métricas reales del Fleet Node.",
        icon: &ACTIVITY_ICON,
    },
    NavItem {
        label: "Couriers",
        blurb: "Couriers vinculados por invitación.",
        icon: &CUSTOMERS_ICON,
    },
    NavItem {
        label: "Entregas",
        blurb: "Entregas activas del turno.",
        icon: &PRODUCTS_ICON,
    },
    NavItem {
        label: "Invitaciones",
        blurb: "Invitaciones QR y código del Fleet Node.",
        icon: &MAIL_ICON,
    },
    NavItem {
        label: "Incidentes",
        blurb: "Triage de incidentes.",
        icon: &SHIELD_ICON,
    },
    NavItem {
        label: "Reportes",
        blurb: "CSV al portapapeles.",
        icon: &DOWNLOAD_ICON,
    },
    NavItem {
        label: "Administración",
        blurb: "Nodo, permisos, retención y auditoría.",
        icon: &LOCK_ICON,
    },
    NavItem {
        label: "Ajustes",
        blurb: "Preferencias de la aplicación.",
        icon: &SETTINGS_ICON,
    },
];

const NEGOCIO_NAV: &[NavItem] = &[
    NavItem {
        label: "Panel",
        blurb: "Resumen de ventas y pedidos del negocio.",
        icon: &STORE_ICON,
    },
    NavItem {
        label: "Pedidos",
        blurb: "Pedidos entrantes y en preparación.",
        icon: &ORDERS_ICON,
    },
    NavItem {
        label: "Productos",
        blurb: "Catálogo, categorías y disponibilidad.",
        icon: &PRODUCTS_ICON,
    },
    NavItem {
        label: "Promociones",
        blurb: "Cupones y descuentos del negocio.",
        icon: &TAG_ICON,
    },
    NavItem {
        label: "Clientes",
        blurb: "Personas que compran y reseñas.",
        icon: &CUSTOMERS_ICON,
    },
    NavItem {
        label: "Horario",
        blurb: "Días y horas de atención.",
        icon: &CLOCK_ICON,
    },
    NavItem {
        label: "Ubicaciones",
        blurb: "Dirección, mapa y pausa de pedidos.",
        icon: &MAP_PIN_ICON,
    },
    NavItem {
        label: "Equipo",
        blurb: "Personal y roles de tu negocio.",
        icon: &USER_ICON,
    },
    NavItem {
        label: "Analíticas",
        blurb: "Ventas y productos más vendidos.",
        icon: &ACTIVITY_ICON,
    },
    NavItem {
        label: "Ajustes",
        blurb: "Preferencias del negocio.",
        icon: &SETTINGS_ICON,
    },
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
const PANEL_PAD: f32 = 18.0;
const PANEL_GAP: f32 = 10.0;
const OUTER_PAD: f32 = 12.0;
const PANEL_RADIUS: f32 = 20.0;
const NAV_H: f32 = 38.0;
const NAV_RADIUS: f32 = 12.0;
const NAV_INDICATOR_H: f32 = 14.0;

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
    if s.reduce_motion {
        cx.reduced_motion(true);
    }
    let insets = cx.chrome_insets();
    cx.caption_color(t.text);

    let window_w = cx.window_width();
    let window_h = cx.window_height();
    // The launch cover fills the entire client area. Avoid building a hidden
    // catalog, loading its photos or advancing its animations underneath it.
    if s.landing && !s.onboarding {
        let reduced_motion = cx.is_reduced_motion();
        let glass = cx.blur_allowed();
        let mut layer = col()
            .key("window")
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(crate::landing::overlay(
                s,
                window_w,
                window_h,
                insets.trailing,
                reduced_motion,
                glass,
                &t,
                s.theme_style,
                dark,
            ));
        if crate::host_mode::is_shell_hosted() {
            layer = layer.child(
                row()
                    .key("landing-window-controls")
                    .pin(None, Some(8.0), Some(8.0), None)
                    .child(window_controls_colored(&t, t.text)),
            );
        }
        return layer.child(toasts::view(s, &t));
    }
    let sidebar_w = if s.sidebar_open {
        (window_w * SIDEBAR_RATIO).clamp(220.0, 320.0)
    } else {
        0.0
    };

    // The temporary customer↔courier chat opens automatically and only while an
    // active order exists; the user can collapse it for full-width browsing.
    // Without an active order the collapsed flag is ignored so the workspace
    // panel always takes the full width.
    let chat_available = s.role == Role::Cliente && s.active_order.is_some();
    let chat_open = chat_available && !s.chat_collapsed;
    let available = window_w - sidebar_w - if s.sidebar_open { OUTER_PAD } else { OUTER_PAD * 2.0 };
    let panel_width = if chat_open { (available - PANEL_GAP) / 2.0 } else { available };
    let content_width = panel_width - 2.0 * (PANEL_PAD + 1.0);
    let settings_open = match s.role {
        Role::Cliente => s.selected == 4 && s.business_view.is_none(),
        Role::CourierAdmin => s.selected == 7,
        Role::Negocio => s.selected == 9,
    };
    let workspace = if settings_open {
        crate::settings::settings_page(s, &t, cx.gpu_adapter_info())
    } else {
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
            .child(left_panel(s, &t, content_width));
        if chat_open {
            panels = panels.child(chat::panel(s, &t));
        }
        row()
            .key("workspace")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(sidebar(s, &t, sidebar_w))
            .child(panels)
    };

    let app_aurora = if s.experimental_aurora && !s.landing && !s.onboarding {
        let boost = if s.experimental_wow { 1.30 } else { 1.0 };
        Some(
            rune_fx::aurora(
                AuroraSpec::new(
                    [
                        t.canvas,
                        t.hero_from,
                        rune_fx::aurora_hue(&t, s.theme_style),
                        t.panel_alt,
                    ],
                    (if dark { 0.44 } else { 0.32 }) * boost,
                    !s.reduce_motion,
                )
                .speed(if s.experimental_wow { 0.24 } else { 0.14 })
                .seed(0.8),
            )
            .key("app-aurora")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full(),
        )
    } else {
        None
    };

    let mut root = col()
        .key("window")
        .w_full()
        .h_full()
        .fill(t.canvas)
        .on_key_preview(|state: &mut State, _ev, _tx| {
            if state.swap_active() {
                state.finish_swap();
            }
            false
        });
    if let Some(aurora) = app_aurora {
        root = root.child(aurora);
    }
    root = root
        .child(titlebar(s, &t, insets.leading, insets.trailing))
        .child(workspace);
    // Modal mounting order (bottom → top): Cliente commerce/location flows,
    // order tracking, command palette, onboarding, notifications, toasts last.
    // Cliente commerce/location modals only exist in the Cliente shell.
    if s.role == Role::Cliente && s.product_view.is_some() {
        root = root.child(shop::product_modal(s, &t));
    }
    if s.role == Role::Cliente && s.flow.is_some() {
        root = root.child(shop::checkout_modal(s, &t));
    }
    if matches!(s.role, Role::Cliente | Role::CourierAdmin) && s.location_modal {
        root = root.child(crate::location::location_modal(s, &t, cx.window_height()));
    }
    if s.role == Role::Cliente && s.order_tracking.is_some() {
        root = root.child(tracking::detail_modal(s, &t));
    }
    if let Some(owner) = crate::merchant::owned_business_index(s) {
    if s.merchant.draft.as_ref().is_some_and(|d| d.business_idx == owner) {
        root = root.child(crate::merchant::product_form(s, &t, cx.window_height()));
    }
    if s.merchant.promo_draft.as_ref().is_some_and(|d| d.business_idx == owner) {
        root = root.child(crate::merchant::promo_form(s, &t));
    }
    if s.merchant.hours_draft.as_ref().is_some_and(|d| d.business_idx == owner) {
        root = root.child(crate::merchant::hours_form(s, &t));
    }
    if s.merchant.team_draft.as_ref().is_some_and(|d| d.business_idx == owner) {
        root = root.child(crate::merchant::team_form(s, &t));
    }
    if s.merchant.business_edit_open && s.merchant.editing_business == owner.checked_sub(crate::catalog::business_base()) {
        root = root.child(crate::merchant::business_edit_form(s, &t));
    }
    if s.merchant.category_draft.as_ref().is_some_and(|d| d.business_idx == owner) {
        root = root.child(crate::merchant::category_form(s, &t));
    }
    }
    if s.role == Role::CourierAdmin && s.agency.rename_open {
        root = root.child(crate::agency::rename_modal(s, &t));
    }
    if s.role == Role::CourierAdmin && s.agency.invite_modal.is_some() {
        root = root.child(crate::agency_ops::invite_modal(s, &t));
    }
    if s.role == Role::CourierAdmin && s.agency.invite_detail.is_some() {
        root = root.child(crate::agency_ops::invite_detail_modal(s, &t));
    }
    if s.role == Role::CourierAdmin && s.agency.incident_modal.is_some() {
        root = root.child(crate::agency_ops::incident_modal(s, &t));
    }
    if s.role == Role::CourierAdmin && s.agency.incident_detail.is_some() {
        root = root.child(crate::agency_ops::incident_detail_modal(s, &t));
    }
    if s.role == Role::CourierAdmin && s.agency.confirm_modal.is_some() {
        root = root.child(crate::agency_ops::confirm_modal(s, &t));
    }
    if let Some(reset) = s.disclosure.confirmation {
        root = root.child(crate::settings::reset_dialog(reset, &t));
    }
    if s.font_picker_open {
        root = root.child(crate::settings::font_picker_dialog(s, &t, cx.window_height()));
    }
    if s.command_open {
        root = root.child(palette::command_palette(s, &t));
    }
    if s.onboarding {
        root = root.child(onboarding::overlay(s, &t));
    }
    let update_prompt_visible =
        s.update_available || (s.swap_active() && s.swap_progress < 0.12);
    if update_prompt_visible && !s.onboarding && !s.landing {
        root = root.child(update_popup(s, &t));
    }
    if s.update_notice_until.is_some() && !s.onboarding && !s.landing {
        root = root.child(update_notice_card(&t));
    }
    if s.role == Role::Cliente && s.notifications_open && !s.landing {
        root = root.child(notifications::panel(s, &t));
    }
    if s.account_menu_open && s.account.is_some() && !s.auth.open && !s.landing {
        root = root.child(account_menu(s, &t));
    }
    if s.auth.open && !s.onboarding {
        root = root.child(crate::auth::overlay(s, &t, window_h));
    }
    if s.developer_hud && !s.landing && !s.onboarding {
        let adapter = cx.gpu_adapter_info();
        root = root.child(developer_hud(s, &t, adapter));
    }
    root = root.child(toasts::view(s, &t));
    // Only arm the capture while the restart prompt can actually be accepted.
    if !cx.is_reduced_motion()
        && (s.swap_active() || (update_prompt_visible && !s.onboarding && !s.landing))
    {
        let swap_data = if s.swap_active() {
            s.swap_effect_data()
        } else {
            [-1.0, 0.0, 0.0, 0.0]
        };
        root = root.child(crate::transition::effect_slot(swap_data));
    }
    root
}

/// Account popover for a signed-in local session.
fn account_menu(s: &State, t: &Tokens) -> El {
    let Some(account) = &s.account else {
        return col();
    };
    let sign_out = interactive(
        row()
            .key("account-sign-out")
            .role("button")
            .label("Cerrar sesión")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(36.0)
            .px(14.0)
            .radius(18.0)
            .center_y()
            .justify_center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| crate::auth::sign_out(state))
            .child(
                text("Cerrar sesión")
                    .font(theme::TAB_LABEL)
                    .color(t.text),
            ),
    );
    let close = interactive(
        row()
            .key("account-menu-close")
            .role("button")
            .label("Cancelar")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(36.0)
            .px(12.0)
            .radius(18.0)
            .center_y()
            .justify_center()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| state.account_menu_open = false)
            .child(
                text("Cancelar")
                    .font(theme::TAB_LABEL)
                    .color(t.text_secondary),
            ),
    );

    let menu = col()
        .key("account-menu")
        .role("dialog")
        .label("Cuenta y perfil")
        .on_escape(|state: &mut State, _tx: &mut rune::Tx| state.account_menu_open = false)
        .modal_tx(true, |state: &mut State, _tx: &mut rune::Tx| {
            state.account_menu_open = false;
        })
        .focus_return("profile-chip")
        .pin(Some(16.0), None, None, Some(92.0))
        .w(300.0)
        .radius(crate::ui::POPOVER_RADIUS)
        .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.4).contrast(1.02))
        .fill(t.panel.alpha(0.86))
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(12.0, 30.0, theme::shadow(t))
        .padding(14.0)
        .gap(10.0)
        .child(
            text(account.email.clone())
                .font(theme::CARD_TITLE)
                .color(t.text)
                .clip_x(),
        )
        .child(
            text(format!(
                "{} · {}",
                account.role.label(),
                match &s.cloud.status {
                    crate::cloud::CloudStatus::Online => "En línea",
                    crate::cloud::CloudStatus::Connecting => "Conectando…",
                    crate::cloud::CloudStatus::Error(_) => "Sin conexión",
                    crate::cloud::CloudStatus::Disabled => "Sesión local",
                }
            ))
            .font(theme::CAPTION)
            .color(t.text_secondary),
        );
    menu.child(row().w_full().gap(8.0).child(sign_out).child(close))
}

/// Bottom-left update prompt shown when an update is available. The primary
/// action accepts the update and runs the restart/lens sequence.
fn update_popup(s: &State, t: &Tokens) -> El {
    let restarting = s.swap_active();
    let version = s.updater.pending_version();
    let title = match version {
        Some(version) => format!("Actualización lista · v{version}"),
        None => "Actualización lista".to_string(),
    };
    let body = match version {
        Some(version) => format!(
            "LUMON v{version} está lista. Tus sesiones siguen activas mientras se reinicia."
        ),
        None => "Tus sesiones siguen activas mientras LUMON se reinicia.".to_string(),
    };
    let primary_label = if restarting { "Reiniciando…" } else { "Reiniciar" };
    let primary_help = if restarting {
        "Reiniciando la interfaz"
    } else if version.is_some() {
        "Reiniciar e instalar la actualización"
    } else {
        "Reiniciar la interfaz"
    };
    let primary = crate::rune_fx::plastic(interactive(
        row()
            .key("update-button")
            .role("button")
            .label(primary_label)
            .help(primary_help)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(36.0)
            .px(14.0)
            .gap(6.0)
            .radius(18.0)
            .center_y()
            .justify_center()
            .fill(t.accent)
            .border(1.0, t.accent_border)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_indicator)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| {
                if !state.swap_active() {
                    state.accept_update();
                }
            })
            .child(icon(&DOWNLOAD_ICON, 14.0).color(t.on_accent))
            .child(
                text(primary_label)
                    .font(theme::TAB_LABEL)
                    .color(t.on_accent),
            ),
    ));
    let primary = if s.experimental_metal {
        crate::rune_fx::metal_frame(primary, 18.0, false, t, !s.reduce_motion)
    } else {
        primary
    };
    let secondary = interactive(
        row()
            .key("update-dismiss")
            .role("button")
            .label("Después")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(36.0)
            .px(12.0)
            .radius(18.0)
            .center_y()
            .justify_center()
            .fill(t.control)
            .border(1.0, t.control_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                if !state.swap_active() {
                    state.dismiss_update();
                }
            })
            .child(
                text("Después")
                    .font(theme::TAB_LABEL)
                    .color(t.text_secondary),
            ),
    );

    col()
        .key("update-popup")
        .role("dialog")
        .label("Actualización lista")
        .on_escape(|state: &mut State, _tx: &mut rune::Tx| {
            if !state.swap_active() {
                state.dismiss_update();
            }
        })
        .pin(Some(16.0), None, None, Some(92.0))
        .w(320.0)
        .radius(crate::ui::POPOVER_RADIUS)
        .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.4).contrast(1.02))
        .fill(t.panel.alpha(0.86))
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(12.0, 30.0, theme::shadow(t))
        .padding(14.0)
        .gap(12.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    el().size(30.0, 30.0)
                        .radius(15.0)
                        .fill(t.accent_soft)
                        .center()
                        .shrink()
                        .child(icon(&DOWNLOAD_ICON, 15.0).color(t.accent_text)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(title)
                                .font(theme::PANEL_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text(body)
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                ),
        )
        .child(row().w_full().gap(8.0).child(primary).child(secondary))
}

/// Persistent post-update notice shown bottom-left after the lens settles.
fn update_notice_card(t: &Tokens) -> El {
    col()
        .key("update-notice")
        .role("status")
        .label("Interfaz actualizada. Tu sesión sigue activa.")
        .pin(Some(16.0), None, None, Some(92.0))
        .w(300.0)
        .radius(18.0)
        .continuous_corners()
        .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.35).contrast(1.02))
        .fill(t.panel.alpha(0.86))
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(12.0, 30.0, theme::shadow(t))
        .padding(14.0)
        .gap(2.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(
                    el().size(26.0, 26.0)
                        .radius(9.0)
                        .shrink()
                        .center()
                        .fill(t.accent_soft)
                        .border(1.0, t.accent_border.alpha(0.5))
                        .border_layout()
                        .child(icon(&CHECK_ICON, 13.0).color(t.accent_text)),
                )
                .child(
                    text("Interfaz actualizada")
                        .font(theme::PANEL_TITLE)
                        .color(t.text),
                ),
        )
        .child(
            text("Tu sesión sigue activa.")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        )
}

/// Compact developer HUD pinned below the titlebar: real mode/theme/layer
/// status and the last measured frame p95 from `diagnostics::Diagnostics`.
fn developer_hud(s: &State, t: &Tokens, adapter: Option<&rune::AdapterInfo>) -> El {
    let mode = if t.canvas.luminance() < 0.5 {
        "Oscuro"
    } else {
        "Claro"
    };
    let layers = {
        let mut items: Vec<&str> = Vec::new();
        if s.experimental_aurora {
            items.push("Aurora");
        }
        if s.experimental_glass {
            items.push("Cristal");
        }
        if s.experimental_metal {
            items.push("Metal");
        }
        if s.experimental_wow {
            items.push("Wow");
        }
        if items.is_empty() { "Clásico".to_string() } else { items.join("·") }
    };
    let frame = s
        .diagnostics
        .frame
        .map(|(p95, count)| format!("p95 {p95:.1} ms · {count} cuadros"))
        .unwrap_or_else(|| "p95 —".to_string());
    row()
        .key("developer-hud")
        .role("status")
        .label("HUD de desarrollo")
        .inert()
        .pin(Some(46.0), Some(14.0), None, None)
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(15.0)
        .continuous_corners()
        .backdrop_blur(rune::BackdropBlur::new(14.0).saturate(1.2))
        .fill(t.panel.alpha(0.84))
        .border(1.0, t.accent_border)
        .border_layout()
        .shadow(4.0, 12.0, theme::shadow(t))
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent_indicator))
        .child(
            text("Rune FX")
                .font(theme::CHIP_SUB)
                .color(t.accent_text),
        )
        .child(
            text(format!(
                "{} · {} · {} · {}",
                s.theme_style.label(),
                mode,
                crate::settings::renderer_status_label(adapter),
                layers
            ))
            .font(theme::CHIP_SUB)
            .color(t.text),
        )
        .child(
            text(frame)
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        )
}

/// Borderless, divider-free global titlebar: sidebar toggle at the far left, native
/// window controls at the far right (drawn by Rune over the trailing chrome inset).
fn titlebar(s: &State, t: &Tokens, leading: f32, trailing: f32) -> El {
    let shell_hosted = crate::host_mode::is_shell_hosted();
    let trailing = if shell_hosted { 0.0 } else { trailing };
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
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .no_window_drag()
            .size(30.0, 30.0)
            .radius(10.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| state.sidebar_open = !state.sidebar_open)
            .child(icon(&SIDEBAR_ICON, 15.0).color(t.text_secondary)),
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
    // Collapsed sidebar: the brand mark takes the freed titlebar slot next to
    // the toggle so the window keeps its identity. Never shown while the
    // sidebar is open (the sidebar already carries navigation context).
    if !s.sidebar_open {
        bar = bar.child(
            row()
                .key("titlebar-brand")
                .center_y()
                .gap(7.0)
                .pl(2.0)
                .child(if s.experimental_metal {
                    rune_fx::brand_orb(22.0, t, s.theme_style, !s.reduce_motion)
                } else {
                    el().size(22.0, 22.0)
                        .center()
                        .child(icon(&BEACON, 15.0).color(t.brand))
                })
                .child(text("LUMON").font(theme::CHIP_TITLE).color(t.text)),
        );
    }
    if s.role == Role::Cliente {
        bar = bar.child(spacer());
        // Only offered while an active order owns a chat that the user
        // collapsed; without one there is nothing to restore.
        if s.active_order.is_some() && s.chat_collapsed {
            bar = bar.child(chat_expand_button(t));
        }
        bar = bar
            .child(palette::command_button(s, t))
            .child(notifications::bell_button(s, t))
            .child(shop::cart_button(s, t));
    }
    if shell_hosted {
        if s.role != Role::Cliente {
            bar = bar.child(spacer());
        }
        bar = bar.child(window_controls(t));
    }
    bar
}

/// Caption controls drawn inside the app when the persistent shell owns the
/// window (decorations disabled). In standalone mode Rune/Windows draws the
/// native caption buttons in the trailing chrome inset instead.
pub(crate) fn window_controls(t: &Tokens) -> El {
    window_controls_colored(t, t.text_secondary)
}

fn window_controls_colored(t: &Tokens, glyph_color: rune::Color) -> El {
    let button = |key: &'static str,
                  label: &'static str,
                  glyph: &'static rune::Icon,
                  action: crate::host_mode::HostWindowAction| {
        interactive(
            el().key(key)
                .role("button")
                .label(label)
                .help(label)
                .focusable(true)
                .press_on_return()
                .focus_ring(1.5, 1.0, t.focus)
                .no_window_drag()
                .size(40.0, 28.0)
                .radius(8.0)
                .center()
                .hover_fill(t.hover)
                .press_fill(t.press)
                .on_press(move |_state: &mut State, _tx: &mut rune::Tx| {
                    let _ = crate::host_mode::request_window_action(action);
                })
                .child(icon(glyph, 14.0).color(glyph_color)),
        )
    };
    row()
        .key("window-controls")
        .gap(2.0)
        .center_y()
        .child(button(
            "window-minimize",
            "Minimizar",
            &MINUS_ICON,
            crate::host_mode::HostWindowAction::Minimize,
        ))
        .child(button(
            "window-maximize",
            "Maximizar",
            &MAXIMIZE_ICON,
            crate::host_mode::HostWindowAction::Maximize,
        ))
        .child(button(
            "window-close",
            "Cerrar",
            &X_ICON,
            crate::host_mode::HostWindowAction::Close,
        ))
}

/// Titlebar capsule shown while the temporary chat is collapsed: restores the
/// split customer↔courier chat beside the marketplace panel.
fn chat_expand_button(t: &Tokens) -> El {
    interactive(
        row()
            .key("chat-expand")
            .role("button")
            .label("Mostrar chat")
            .help("Mostrar chat")
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .no_window_drag()
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(15.0)
            .fill(t.accent_soft)
            .border(1.0, t.accent_border)
            .border_layout()
            .hover(t.accent_wash)
            .press(t.press)
            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                state.chat_collapsed = false;
                let ring = tx.focus_visible();
                tx.focus_when_shown("chat-collapse", ring);
            })
            .child(icon(&CHAT_ICON, 15.0).color(t.accent_text))
            .child(
                text("Mostrar chat")
                    .font(theme::NAV_LABEL)
                    .color(t.accent_text),
            ),
    )
}

/// Persistent collapsible sidebar (~20% width) sitting directly on the base canvas:
/// no card surface, no border, no divider. Navigation pills + profile chip at the
/// bottom-left corner.
fn sidebar(s: &State, t: &Tokens, width: f32) -> El {
    let nav_items = nav_for(s.role);
    let brand_mark = if s.experimental_metal {
        rune_fx::brand_orb(28.0, t, s.theme_style, !s.reduce_motion)
    } else {
        el().size(28.0, 28.0)
            .center()
            .child(icon(&BEACON, 20.0).color(t.brand))
    };
    let brand = row()
        .key("sidebar-brand")
        .w_full()
        .h(46.0)
        .px(6.0)
        .gap(10.0)
        .center_y()
        .child(brand_mark)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(0.0)
                .child(
                    text("LUMON")
                        .font(theme::CHIP_TITLE)
                        .color(t.text),
                )
                .child(
                    text(s.theme_style.label())
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                ),
        );
    let mut nav = col().key("nav-list").w_full().gap(4.0);
    for (idx, item) in nav_items.iter().enumerate() {
        let active = s.selected == idx;
        let fg = if active {
            t.accent_text
        } else {
            t.text_secondary
        };
        let badge = match (s.role, item.label) {
            (Role::Cliente, "Pedidos") => s.orders.len(),
            (Role::Cliente, "Favoritos") => s.favorites.len(),
            _ => 0,
        };
        let mut pill = row()
            .key(format!("nav-{idx}"))
            .role("button")
            .label(if badge > 0 {
                format!("{} ({badge})", item.label)
            } else {
                item.label.to_string()
            })
            .checked(active)
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .w_full()
            .h(NAV_H)
            .px(7.0)
            .gap(9.0)
            .radius(NAV_RADIUS)
            .continuous_corners()
            .center_y()
            .fill(if active {
                t.accent_soft
            } else {
                rune::Color::TRANSPARENT
            })
            .border(1.0, if active {
                t.accent_border.alpha(0.55)
            } else {
                rune::Color::TRANSPARENT
            })
            .border_layout()
            .hover(t.hover)
            .hover_fill(if active { t.accent_wash } else { t.control })
            .press(t.press)
            .on_press(move |state: &mut State| {
                // Leaving a business storefront never keeps the left panel
                // pinned to it after a sidebar navigation.
                state.go_to(idx);
            });
        if active {
            // Selected pill marker: a 2px accent bar pinned to the pill's left
            // edge, vertically centred (h 16 inside the 38px pill).
            pill = pill.child(
                el().key(format!("nav-indicator-{idx}"))
                    .absolute(0.0, (NAV_H - NAV_INDICATOR_H) / 2.0)
                    .size(2.0, NAV_INDICATOR_H)
                    .radius(1.0)
                    .fill(t.accent_indicator),
            );
        }
        let mut entry = interactive(
            pill.child(
                el().size(26.0, 26.0)
                    .shrink()
                    .radius(8.0)
                    .center()
                    .fill(if active {
                        t.panel.alpha(0.55)
                    } else {
                        t.control.alpha(0.55)
                    })
                    .border(1.0, if active {
                        t.accent_border.alpha(0.5)
                    } else {
                        t.panel_border.alpha(0.75)
                    })
                    .border_layout()
                    .child(icon(item.icon, 15.0).color(fg)),
            )
            .child(text(item.label).font(theme::NAV_LABEL).color(fg)),
        );
        if badge > 0 {
            entry = entry.child(spacer()).child(
                row()
                    .key(format!("nav-badge-{idx}"))
                    .h(18.0)
                    .min_w(18.0)
                    .px(5.0)
                    .radius(9.0)
                    .center_y()
                    .justify_center()
                    .fill(if active { t.accent } else { t.control_strong })
                    .child(
                        text(format!("{badge}"))
                            .font(theme::CHIP_SUB)
                            .color(if active {
                                t.on_accent
                            } else {
                                t.text_secondary
                            }),
                    ),
            );
        }
        nav = nav.child(entry);
    }

    let profile_title = s.role.label();
    let profile_subtitle = s
        .account
        .as_ref()
        .map(|account| account.email.clone())
        .unwrap_or_else(|| "Cambiar perfil".to_string());
    let profile = interactive(
        row()
            .key("profile-chip")
            .role("button")
            .label("Cuenta y perfil")
            .help(if s.account.is_some() {
                "Abrir cuenta"
            } else {
                "Cambiar perfil"
            })
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .w_full()
            .h(48.0)
            .px(8.0)
            .gap(10.0)
            .radius(24.0)
            .center_y()
            .backdrop_blur(rune::BackdropBlur::new(14.0).saturate(1.3))
            .fill(if s.experimental_glass {
                t.control.alpha(0.72)
            } else {
                t.control
            })
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                if state.account.is_some() {
                    state.account_menu_open = !state.account_menu_open;
                } else {
                    // Pre-auth profile switch: roles are separate shells, so
                    // reset per-role selection and drafts when cycling profiles.
                    state.cycle_profile();
                }
            })
            .child(
                // Avatar stack: 32px initial disc + 9px accent status dot at
                // the bottom-right, ringed in the chip tone for separation.
                el().key("profile-avatar")
                    .size(32.0, 32.0)
                    .child(
                        el().absolute(0.0, 0.0)
                            .size(32.0, 32.0)
                            .radius(16.0)
                            .fill(t.accent_soft)
                            .center()
                            .child(icon(&USER_ICON, 16.0).color(t.accent_text)),
                    )
                    .child(
                        el().key("profile-status")
                            .absolute(23.0, 23.0)
                            .size(9.0, 9.0)
                            .radius(4.5)
                            .fill(t.accent)
                            .border(1.5, t.control)
                            .border_layout(),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(text(profile_title).font(theme::CHIP_TITLE).color(t.text))
                    .child(
                        text(profile_subtitle)
                            .font(theme::CAPTION)
                            .color(t.text_secondary)
                            .clip_x(),
                    ),
            )
            .child(icon(&CHEVRON_RIGHT_ICON, 14.0).color(t.text_secondary)),
    );

    let version = col()
        .key("sidebar-version")
        .w_full()
        .gap(3.0)
        .child(
            el().w_full()
                .h(1.0)
                .mb(3.0)
                .linear_gradient(
                    0.0,
                    [
                        (0.0, t.panel_border.alpha(0.0)),
                        (0.5, t.panel_border.alpha(0.65)),
                        (1.0, t.panel_border.alpha(0.0)),
                    ],
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_center()
                .gap(6.0)
                .child(
                    el().size(5.0, 5.0)
                        .radius(2.5)
                        .fill(t.accent_indicator),
                )
                .child(
                    text(format!(
                        "v.{} Hecho para Limón y el mundo",
                        crate::updater::current_version()
                    ))
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
                ),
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
                .child(brand)
                .child(
                    el().w_full()
                        .h(1.0)
                        .my(5.0)
                        .linear_gradient(
                            0.0,
                            [
                                (0.0, t.accent_border.alpha(0.38)),
                                (0.55, t.panel_border.alpha(0.28)),
                                (1.0, t.panel_border.alpha(0.0)),
                            ],
                        ),
                )
                .child(nav)
                .child(spacer())
                .child(profile)
                .child(version),
        )
}

pub(crate) fn panel_shell(key: &'static str, t: &Tokens) -> El {
    let dark = t.canvas.luminance() < 0.5;
    let glow = el()
        .key("panel-glow")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h(240.0)
        .radial_gradient(
            [0.86, 0.0],
            440.0,
            [
                (0.0, t.accent.alpha(if dark { 0.12 } else { 0.08 })),
                (0.5, t.accent.alpha(if dark { 0.04 } else { 0.03 })),
                (1.0, t.accent.alpha(0.0)),
            ],
        );
    let dark = t.canvas.luminance() < 0.5;
    let top_highlight = el()
        .key("panel-highlight")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h(1.0)
        .linear_gradient(
            0.0,
            [
                (0.0, t.panel_border.alpha(0.0)),
                (0.22, if dark { t.text.alpha(0.10) } else { t.panel.alpha(0.90) }),
                (0.78, if dark { t.text.alpha(0.06) } else { t.panel.alpha(0.70) }),
                (1.0, t.panel_border.alpha(0.0)),
            ],
        );
    col()
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .radius(PANEL_RADIUS)
        .clip_rounded(PANEL_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(8.0, 24.0, theme::shadow(t))
        .padding(PANEL_PAD)
        .gap(12.0)
        .child(glow)
        .child(top_highlight)
}

fn left_panel(s: &State, t: &Tokens, width: f32) -> El {
    // A Cliente business storefront takes over the left panel while the
    // sidebar keeps its current selection; the storefront's own back control
    // clears `business_view` to return to the underlying section.
    if let (Role::Cliente, Some(biz)) = (s.role, s.business_view)
        && crate::catalog::businesses().get(biz).is_some()
    {
        return crate::storefront::panel(s, t, biz, width);
    }
    if s.role == Role::Negocio {
        if crate::merchant::owned_business_index(s).is_none() {
            return crate::merchant::business_setup_panel(s, t);
        }
        return match s.selected {
            0 => roles::negocio_panel(s, t),
            1 => roles::negocio_orders_panel(s, t),
            2 => roles::negocio_catalog_panel(s, t),
            3 => crate::merchant::promotions_panel(s, t),
            4 => roles::negocio_customers_panel(s, t),
            5 => crate::merchant::hours_panel(s, t),
            6 => crate::merchant::locations_panel(s, t),
            7 => crate::merchant::team_panel(s, t),
            8 => crate::merchant::analytics_panel(s, t),
            _ => roles::negocio_panel(s, t),
        };
    }
    if s.role == Role::CourierAdmin {
        return match s.selected {
            0 => crate::agency::dashboard_panel(s, t),
            1 => crate::agency::couriers_panel(s, t),
            2 => roles::courier_deliveries_panel(s, t),
            3 => crate::agency_ops::invites_panel(s, t),
            4 => crate::agency_ops::incidents_panel(s, t),
            5 => crate::agency_ops::reports_panel(s, t),
            6 => crate::agency_ops::administration_panel(s, t),
            _ => crate::agency::dashboard_panel(s, t),
        };
    }
    if s.selected == 0 {
        return match s.role {
            Role::Cliente => home::home_panel(s, t, width),
            Role::Negocio => roles::negocio_panel(s, t),
            Role::CourierAdmin => roles::courier_admin_panel(s, t),
        };
    }
    if s.role == Role::Cliente && s.selected == 1 {
        return explore::explore_panel(s, t, width);
    }
    if s.role == Role::Cliente && s.selected == 2 {
        return shop::orders_panel(s, t);
    }
    if s.role == Role::Cliente && s.selected == 3 {
        return home::favorites_panel(s, t, width);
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
            row()
                .key(format!("left-tab-{idx}"))
                .role("tab")
                .label(*label)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .h(28.0)
                .px(14.0)
                .radius(14.0)
                .center_y()
                .fill(if active { t.accent_soft } else { t.control })
                .border(1.0, if active { t.accent_border } else { t.control })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .hover_fill(if active { t.accent_wash } else { t.control_strong })
                .press_fill(if active { t.accent_wash } else { t.control_strong })
                .on_press(move |state: &mut State| state.set_left_tab(idx))
                .child(text(*label).font(theme::TAB_LABEL).color(if active {
                    t.accent_text
                } else {
                    t.text_secondary
                })),
        ));
    }

    let (title, body) = if s.left_tab == 0 {
        (section.label, section.blurb)
    } else {
        (
            "Sin actividad",
            "La actividad de tu espacio aparecerá aquí.",
        )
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
