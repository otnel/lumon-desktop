//! Ajustes (Cliente) — tema, perfil, sesión, atajos y datos.
//!
//! Compact two-column layout: every row is a title + action, no prose.

use rune::{Color, El, Icon, ScrollSpec, col, el, icon, row, text};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::{
    ACTIVITY_ICON, BAG_ICON, CHECK_ICON, COMMAND_ICON, COMPASS_ICON, INFO_ICON, LAYERS_ICON,
    MAP_PIN_ICON, MONITOR_ICON, MOON_ICON, PALETTE_ICON, REPEAT_ICON, SHIELD_ICON, SLIDERS_ICON,
    SUN_ICON, TRASH_ICON, USER_ICON,
};
use crate::theme::{self, Appearance, ThemeStyle, Tokens};
use crate::toasts;
use crate::view::{interactive, panel_shell};

pub fn settings_panel(s: &State, t: &Tokens) -> El {
    let scroll = col()
        .key("settings-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(12.0)
        .child(
            row()
                .key("settings-header")
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Ajustes").font(theme::SECTION_TITLE).color(t.text))
                .child(
                    text(format!(
                        "{} · {}",
                        s.theme_style.label(),
                        s.appearance.label()
                    ))
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
                ),
        )
        .child(theme_card(s, t))
        .child(update_card(s, t))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .min_w(340.0)
                .gap(12.0)
                .child(profile_card(s, t).grow(1.0))
                .child(session_card(s, t).grow(1.0)),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .min_w(340.0)
                .gap(12.0)
                .child(shortcuts_card(t).grow(1.0))
                .child(data_card(t).grow(1.0)),
        );

    panel_shell("panel-left", t).child(scroll)
}

fn card(key: &'static str, t: &Tokens) -> El {
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(6.0)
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

fn hairline(key: &'static str, t: &Tokens) -> El {
    el().key(key).w_full().h(1.0).fill(t.panel_border)
}

fn pill(
    key: &'static str,
    label: &'static str,
    a11y: &'static str,
    glyph: Option<&'static Icon>,
    fg: Color,
    destructive: bool,
    enabled: bool,
    disabled_help: Option<&'static str>,
    t: &Tokens,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let base = row()
        .key(key)
        .role("button")
        .label(a11y)
        .h(30.0)
        .px(12.0)
        .gap(6.0)
        .radius(15.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout();
    let mut button = if enabled {
        interactive(
            base.focusable(true)
            .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .hover(t.hover)
                .press(t.press)
                .hover_fill(if destructive {
                    t.danger_soft
                } else {
                    t.control_strong
                })
                .press_fill(t.control_strong)
                .on_press(on_press),
        )
    } else {
        let mut base = base.disabled(true);
        if let Some(reason) = disabled_help {
            base = base.help(reason);
        }
        base
    };
    let fg = if enabled { fg } else { t.text_secondary };
    if let Some(g) = glyph {
        button = button.child(icon(g, 14.0).color(fg));
    }
    button.child(text(label).font(theme::TAB_LABEL).color(fg))
}

fn mini_theme_panel(dark: bool, style: ThemeStyle) -> El {
    let p = theme::tokens(dark, style);
    col()
        .grow(1.0)
        .min_w(0.0)
        .h(58.0)
        .padding(4.0)
        .radius(10.0)
        .fill(p.canvas)
        .border(1.0, p.panel_border)
        .border_layout()
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(5.0)
                .gap(4.0)
                .justify_center()
                .radius(6.0)
                .fill(p.panel)
                .border(1.0, p.panel_border)
                .border_layout()
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(4.0)
                        .child(el().size(7.0, 7.0).radius(3.5).fill(p.accent))
                        .child(el().h(3.0).grow(1.0).radius(1.5).fill(p.control_strong)),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(4.0)
                        .child(el().h(3.0).grow(1.0).radius(1.5).fill(p.control_strong))
                        .child(el().h(8.0).w(18.0).radius(4.0).fill(p.accent)),
                ),
        )
}

fn theme_swatch(
    key: &'static str,
    label: &'static str,
    style: ThemeStyle,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let mark = if selected {
        el().size(18.0, 18.0)
            .radius(9.0)
            .center()
            .fill(t.accent_soft)
            .border(1.0, t.accent)
            .border_layout()
            .child(icon(&CHECK_ICON, 11.0).color(t.accent_text))
    } else {
        el().size(18.0, 18.0)
            .radius(9.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
    };

    let help = match style {
        ThemeStyle::Mono => "Oscuro y blanco",
        ThemeStyle::Color => "Ultramar",
        ThemeStyle::Emerald => "Verde esmeralda",
        ThemeStyle::Sunset => "Coral y ámbar",
        ThemeStyle::Violet => "Violeta",
    };

    interactive(
        row()
            .key(key)
            .role("button")
            .label(format!("Tema {label}"))
            .help(help)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .grow(1.0)
            .min_w(280.0)
            .center_y()
            .gap(10.0)
            .padding(8.0)
            .radius(12.0)
            .fill(if selected {
                t.control_strong
            } else {
                t.control
            })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(on_press)
            .child(
                row()
                    .key("theme-swatch-previews")
                    .inert()
                    .w(144.0)
                    .gap(6.0)
                    .child(mini_theme_panel(true, style))
                    .child(mini_theme_panel(false, style)),
            )
            .child(text(label).font(theme::CARD_TITLE).color(t.text))
            .child(el().grow(1.0))
            .child(mark),
    )
}

fn motion_pill(
    key: &'static str,
    label: &'static str,
    help: &'static str,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if selected {
        t.on_accent
    } else {
        t.text_secondary
    };
    interactive(
        row()
            .key(key)
            .role("button")
            .label(format!("Movimiento {label}"))
            .help(help)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.accent)
            .grow(1.0)
            .h(26.0)
            .radius(13.0)
            .center()
            .fill(if selected { t.accent } else { t.control })
            .border(1.0, if selected { t.accent } else { t.control })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .hover_border(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_press
            } else {
                t.control_strong
            })
            .press_border(if selected {
                t.accent_press
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(fg)),
    )
}

fn appearance_pill(
    key: &'static str,
    label: &'static str,
    glyph: &'static Icon,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if selected {
        t.on_accent
    } else {
        t.text_secondary
    };
    interactive(
        row()
            .key(key)
            .role("button")
            .label(format!("Apariencia {label}"))
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.accent)
            .grow(1.0)
            .h(32.0)
            .gap(6.0)
            .radius(16.0)
            .center()
            .fill(if selected { t.accent } else { t.control })
            .border(1.0, if selected { t.accent } else { t.control })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .hover_border(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_press
            } else {
                t.control_strong
            })
            .press_border(if selected {
                t.accent_press
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(icon(glyph, 14.0).color(fg))
            .child(text(label).font(theme::TAB_LABEL).color(fg)),
    )
}

fn theme_card(s: &State, t: &Tokens) -> El {
    card("settings-theme-card", t)
        .child(
            row()
                .key("settings-theme-head")
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(icon(&PALETTE_ICON, 15.0).color(t.text_secondary))
                        .child(text("Tema").font(theme::PANEL_TITLE).color(t.text))
                        .child(
                            if s.theme_style == ThemeStyle::Mono
                                && s.appearance == Appearance::System
                                && !s.reduce_motion
                            {
                                el().key("settings-reset-theme").hidden(true)
                            } else {
                                pill(
                                    "settings-reset-theme",
                                    "Restablecer",
                                    "Restablecer tema y apariencia",
                                    Some(&REPEAT_ICON),
                                    t.text_secondary,
                                    false,
                                    true,
                                    None,
                                    t,
                                    |state: &mut State, tx: &mut rune::Tx| {
                                        state.theme_style = ThemeStyle::Mono;
                                        state.appearance = Appearance::System;
                                        state.reduce_motion = false;
                                        toasts::push(
                                            state,
                                            tx,
                                            "Tema restablecido",
                                            toasts::ToastKind::Info,
                                        );
                                    },
                                )
                            },
                        ),
                )
                .child(
                    row()
                        .key("appearance-pills")
                        .w(300.0)
                        .h(40.0)
                        .padding(3.0)
                        .gap(2.0)
                        .radius(20.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(appearance_pill(
                            "appearance-system",
                            "Sistema",
                            &MONITOR_ICON,
                            s.appearance == Appearance::System,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::System),
                        ))
                        .child(appearance_pill(
                            "appearance-light",
                            "Claro",
                            &SUN_ICON,
                            s.appearance == Appearance::Light,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::Light),
                        ))
                        .child(appearance_pill(
                            "appearance-dark",
                            "Oscuro",
                            &MOON_ICON,
                            s.appearance == Appearance::Dark,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::Dark),
                        )),
                ),
        )
        .child(
            row()
                .key("settings-motion-row")
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(icon(&ACTIVITY_ICON, 15.0).color(t.text_secondary))
                        .child(text("Movimiento").font(theme::PANEL_TITLE).color(t.text)),
                )
                .child(
                    row()
                        .key("settings-motion-pills")
                        .w(220.0)
                        .h(32.0)
                        .padding(3.0)
                        .gap(2.0)
                        .radius(16.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(motion_pill(
                            "settings-motion-system",
                            "Sistema",
                            "Sigue la preferencia de movimiento del sistema",
                            !s.reduce_motion,
                            t,
                            |state: &mut State| state.reduce_motion = false,
                        ))
                        .child(motion_pill(
                            "settings-motion-reduced",
                            "Reducido",
                            "Mantiene las animaciones en reposo",
                            s.reduce_motion,
                            t,
                            |state: &mut State| state.reduce_motion = true,
                        )),
                ),
        )
        .child(
            row()
                .key("theme-style-pills")
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(theme_swatch(
                    "theme-mono",
                    "Monocromo",
                    ThemeStyle::Mono,
                    s.theme_style == ThemeStyle::Mono,
                    t,
                    |state: &mut State| state.set_theme_style(ThemeStyle::Mono),
                ))
                .child(theme_swatch(
                    "theme-color",
                    "Ultramar",
                    ThemeStyle::Color,
                    s.theme_style == ThemeStyle::Color,
                    t,
                    |state: &mut State| state.set_theme_style(ThemeStyle::Color),
                ))
                .child(theme_swatch(
                    "theme-emerald",
                    "Esmeralda",
                    ThemeStyle::Emerald,
                    s.theme_style == ThemeStyle::Emerald,
                    t,
                    |state: &mut State| state.set_theme_style(ThemeStyle::Emerald),
                ))
                .child(theme_swatch(
                    "theme-sunset",
                    "Atardecer",
                    ThemeStyle::Sunset,
                    s.theme_style == ThemeStyle::Sunset,
                    t,
                    |state: &mut State| state.set_theme_style(ThemeStyle::Sunset),
                ))
                .child(theme_swatch(
                    "theme-violet",
                    "Violeta",
                    ThemeStyle::Violet,
                    s.theme_style == ThemeStyle::Violet,
                    t,
                    |state: &mut State| state.set_theme_style(ThemeStyle::Violet),
                )),
        )
}

fn update_card(s: &State, t: &Tokens) -> El {
    let ready = s.updater.status == crate::updater::UpdaterStatus::Ready
        && s.updater.prepared.is_some();
    let busy = s.updater.is_busy();
    let status = s.updater.status_text();
    let action = if ready {
        pill(
            "settings-install-update",
            "Reiniciar",
            "Reiniciar e instalar actualización",
            Some(&REPEAT_ICON),
            t.text,
            false,
            true,
            None,
            t,
            |state: &mut State, _tx: &mut rune::Tx| state.accept_update(),
        )
    } else {
        pill(
            "settings-check-updates",
            "Buscar",
            "Buscar actualizaciones",
            Some(&REPEAT_ICON),
            t.text,
            false,
            !busy,
            busy.then_some("Comprobando actualizaciones"),
            t,
            |state: &mut State, tx: &mut rune::Tx| crate::updater::check_now(state, tx),
        )
    };
    let mut card = card("settings-update-card", t)
        .child(card_header(
            "settings-update-head",
            &REPEAT_ICON,
            "Actualizaciones",
            t,
        ))
        .child(meta_row(
            "settings-update-current",
            &INFO_ICON,
            "Versión actual",
            format!("v{}", crate::updater::current_version()),
            t,
        ))
        .child(
            row()
                .key("settings-update-status-row")
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text("Estado")
                                .font(theme::CARD_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text(status)
                                .font(theme::CHIP_SUB)
                                .color(if s.updater.status == crate::updater::UpdaterStatus::Error {
                                    t.danger
                                } else {
                                    t.text_secondary
                                })
                                .wrap(),
                        ),
                )
                .child(action),
        );
    if s.updater.status == crate::updater::UpdaterStatus::Downloading {
        let fraction = s.updater.progress_fraction().clamp(0.01, 0.99);
        card = card.child(
            row()
                .key("settings-update-progress")
                .w_full()
                .h(6.0)
                .radius(3.0)
                .fill(t.control_strong)
                .child(el().h_full().grow(fraction).radius(3.0).fill(t.accent))
                .child(el().h_full().grow(1.0 - fraction)),
        );
    }
    if let Some(error) = s.updater.error.as_deref() {
        card = card.child(
            text(error.to_string())
                .font(theme::CHIP_SUB)
                .color(t.danger)
                .wrap(),
        );
    }
    card.child(crate::merchant_ui::toggle_row(
        "settings-auto-update",
        "Actualizaciones automáticas",
        "Comprueba y descarga versiones firmadas al iniciar y cada 6 horas.",
        s.updater.auto_check,
        false,
        t,
        |state: &mut State| state.updater.auto_check = !state.updater.auto_check,
    ))
}

fn profile_card(s: &State, t: &Tokens) -> El {
    let identity = s
        .account
        .as_ref()
        .map(|account| account.email.clone())
        .unwrap_or_else(|| s.role.label().to_string());
    let action = if s.account.is_some() {
        pill(
            "settings-role",
            "Salir",
            "Cerrar sesión",
            Some(&REPEAT_ICON),
            t.text,
            false,
            true,
            None,
            t,
            |state: &mut State, tx: &mut rune::Tx| {
                crate::auth::sign_out(state);
                toasts::push(
                    state,
                    tx,
                    "Sesión cerrada",
                    toasts::ToastKind::Info,
                );
            },
        )
    } else {
        pill(
            "settings-role",
            "Cambiar",
            "Cambiar perfil",
            Some(&REPEAT_ICON),
            t.text,
            false,
            true,
            None,
            t,
            |state: &mut State, _tx: &mut rune::Tx| {
                state.cycle_profile();
            },
        )
    };
    card("settings-profile-card", t)
        .child(card_header(
            "settings-profile-head",
            &USER_ICON,
            "Perfil",
            t,
        ))
        .child(
            row()
                .key("settings-profile-row")
                .w_full()
                .grow(1.0)
                .center_y()
                .gap(10.0)
                .child(
                    el().key("settings-avatar")
                        .size(40.0, 40.0)
                        .radius(20.0)
                        .fill(t.accent_soft)
                        .center()
                        .child(icon(&USER_ICON, 18.0).color(t.accent_text)),
                )
                .child(
                    text(identity)
                        .font(theme::CARD_TITLE)
                        .color(t.text)
                        .clip_x(),
                )
                .child(el().grow(1.0))
                .child(action),
        )
        .child(hairline("settings-profile-divider", t))
        .child(
            row()
                .key("settings-onboarding-row")
                .w_full()
                .grow(1.0)
                .center_y()
                .gap(10.0)
                .child(
                    el().size(40.0, 40.0)
                        .radius(10.0)
                        .fill(t.control_strong)
                        .center()
                        .child(icon(&COMPASS_ICON, 18.0).color(t.text_secondary)),
                )
                .child(text("Introducción").font(theme::CARD_TITLE).color(t.text))
                .child(el().grow(1.0))
                .child(pill(
                    "settings-onboarding",
                    "Ver",
                    "Ver introducción",
                    None,
                    t.text,
                    false,
                    true,
                    None,
                    t,
                    |state: &mut State, _tx: &mut rune::Tx| {
                        state.onboarding = true;
                    },
                )),
        )
}

fn session_row(
    key: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    destructive: bool,
    enabled: bool,
    action: El,
    t: &Tokens,
) -> El {
    let (fg, tile) = if destructive && enabled {
        (t.danger, t.danger_soft)
    } else {
        (t.text_secondary, t.control_strong)
    };
    row()
        .key(key)
        .w_full()
        .center_y()
        .gap(10.0)
        .child(
            el().size(34.0, 34.0)
                .radius(10.0)
                .fill(tile)
                .center()
                .child(icon(glyph, 16.0).color(fg)),
        )
        .child(text(title).font(theme::CARD_TITLE).color(t.text))
        .child(el().grow(1.0))
        .child(action)
}

fn session_card(s: &State, t: &Tokens) -> El {
    let filters_dirty = !s.search.text.trim().is_empty()
        || s.category != 0
        || s.business_filter.is_some()
        || s.sort != 0
        || s.only_favorites;
    let cart_dirty = !s.cart.is_empty();
    let prefs_dirty = s.theme_style != ThemeStyle::Mono
        || s.appearance != Appearance::System
        || s.reduce_motion
        || !s.updater.auto_check
        || s.user_location.is_some()
        || s.sort != 0
        || s.negocio_business != 0
        || !s.favorites.is_empty()
        || s.onboarding
        || !s.merchant.products.is_empty()
        || !s.merchant.local_businesses.is_empty()
        || !s.merchant.promotions.is_empty()
        || !s.merchant.team.is_empty()
        || !s.merchant.hours.is_empty()
        || s.agency.sample
        || !s.agency.couriers.is_empty()
        || s.agency.name != "Mi agencia"
        || !s.agency.invites.is_empty()
        || !s.agency.incidents.is_empty()
        || !s.agency.audit.is_empty()
        || !s.agency.retention.is_default()
        || !s.agency.retention_scope.is_default()
        || s.agency.diagnostics_last.is_some()
        || s.agency.next_invite_id > 1
        || s.agency.next_incident_id > 1
        || s.agency.next_audit_id > 1;
    let session_dirty = !s.cart.is_empty()
        || !s.favorites.is_empty()
        || !s.orders.is_empty()
        || !s.recent.is_empty()
        || !s.chat_messages.is_empty()
        || !s.notifications.is_empty()
        || s.active_order.is_some()
        || s.product_view.is_some()
        || s.flow.is_some()
        || s.location_modal
        || s.order_tracking.is_some()
        || s.command_open
        || s.notifications_open
        || s.merchant.draft.is_some()
        || s.agency.role_view != crate::agency_ops::FleetRole::Owner
        || s.agency.invite_modal.is_some()
        || s.agency.incident_modal.is_some()
        || s.agency.confirm_modal.is_some()
        || !s.command_query.text.trim().is_empty();
    card("settings-session-card", t)
        .child(card_header(
            "settings-session-head",
            &SHIELD_ICON,
            "Sesión",
            t,
        ))
        .child(session_row(
            "settings-session-filters",
            &SLIDERS_ICON,
            "Restablecer filtros",
            false,
            filters_dirty,
            pill(
                "settings-reset-filters",
                "Restablecer",
                "Restablecer filtros",
                None,
                t.text,
                false,
                filters_dirty,
                Some("No hay filtros activos"),
                t,
                |state: &mut State, tx: &mut rune::Tx| {
                    state.search.replace_text("");
                    state.category = 0;
                    state.business_filter = None;
                    state.sort = 0;
                    state.only_favorites = false;
                    state.business_view = None;
                    state.storefront_query.replace_text("");
                    state.storefront_category = 0;
                    state.explore_price = 0;
                    state.explore_distance = 0;
                    state.explore_biz_query.replace_text("");
                    state.explore_limit = 24;
                    toasts::push(state, tx, "Filtros restablecidos", toasts::ToastKind::Info);
                },
            ),
            t,
        ))
        .child(hairline("settings-session-divider-1", t))
        .child(session_row(
            "settings-session-cart",
            &BAG_ICON,
            "Limpiar carrito",
            false,
            cart_dirty,
            pill(
                "settings-clear-cart",
                "Limpiar",
                "Limpiar carrito",
                None,
                t.text,
                false,
                cart_dirty,
                Some("El carrito está vacío"),
                t,
                |state: &mut State, tx: &mut rune::Tx| {
                    state.cart.clear();
                    toasts::push(state, tx, "Carrito vaciado", toasts::ToastKind::Info);
                },
            ),
            t,
        ))
        .child(hairline("settings-session-divider-prefs", t))
        .child(session_row(
            "settings-session-prefs",
            &REPEAT_ICON,
            "Restablecer preferencias",
            false,
            prefs_dirty,
            pill(
                "settings-reset-prefs",
                "Restablecer",
                "Restablecer preferencias",
                None,
                t.text,
                false,
                prefs_dirty,
                Some("Las preferencias ya están por defecto"),
                t,
                |state: &mut State, tx: &mut rune::Tx| {
                    state.theme_style = ThemeStyle::Mono;
                    state.appearance = Appearance::System;
                    state.reduce_motion = false;
                    state.updater.auto_check = true;
                    state.user_location = None;
                    state.location_draft = Default::default();
                    state.sort = 0;
                    state.negocio_business = 0;
                    state.favorites.clear();
                    state.business_view = None;
                    state.chat_collapsed = false;
                    state.onboarding = false;
                    state.merchant = Default::default();
                    state.agency = Default::default();
                    state.fleet.clear_secret();
                    crate::merchant::sync_catalog(state);
                    crate::persistence::clear();
                    toasts::push(
                        state,
                        tx,
                        "Preferencias restablecidas",
                        toasts::ToastKind::Info,
                    );
                },
            ),
            t,
        ))
        .child(hairline("settings-session-divider-2", t))
        .child(session_row(
            "settings-session-data",
            &TRASH_ICON,
            "Borrar datos de sesión",
            true,
            session_dirty,
            pill(
                "settings-clear-session",
                "Borrar",
                "Borrar datos de sesión",
                None,
                t.danger,
                true,
                session_dirty,
                Some("No hay datos de sesión"),
                t,
                |state: &mut State, tx: &mut rune::Tx| {
                    state.cart.clear();
                    state.favorites.clear();
                    state.orders.clear();
                    state.recent.clear();
                    state.chat_messages.clear();
                    state.notifications.clear();
                    state.notice_seq = 0;
                    state.active_order = None;
                    state.chat_collapsed = false;
                    state.business_view = None;
                    state.explore_price = 0;
                    state.explore_distance = 0;
                    state.explore_biz_query.replace_text("");
                    state.explore_limit = 24;
                    state.storefront_query.replace_text("");
                    state.storefront_category = 0;
                    state.storefront_limit = 24;
                    state.product_view = None;
                    state.flow = None;
                    state.location_modal = false;
                    state.location_draft = Default::default();
                    state.order_tracking = None;
                    state.command_open = false;
                    state.notifications_open = false;
                    state.merchant.draft = None;
                    state.agency.role_view = crate::agency_ops::FleetRole::Owner;
                    state.fleet.clear_secret();
                    state.agency.invite_modal = None;
                    state.agency.incident_modal = None;
                    state.agency.confirm_modal = None;
                    state.command_query.replace_text("");
                    state.toasts.clear();
                    toasts::push(
                        state,
                        tx,
                        "Datos de sesión borrados",
                        toasts::ToastKind::Info,
                    );
                },
            ),
            t,
        ))
}

fn keycap(label: &'static str, t: &Tokens) -> El {
    row()
        .key(format!("keycap-{label}"))
        .h(24.0)
        .min_w(24.0)
        .px(7.0)
        .radius(7.0)
        .center()
        .fill(t.control_strong)
        .border_sides([1.0, 1.0, 2.0, 1.0], t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text))
}

fn shortcut_row(label: &'static str, keys: &[&'static str], t: &Tokens) -> El {
    let mut keycaps = row().key("shortcut-keys").center_y().gap(4.0);
    for key in keys {
        keycaps = keycaps.child(keycap(key, t));
    }
    row()
        .key(format!("shortcut-{label}"))
        .w_full()
        .h(30.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(text(label).font(theme::CARD_TITLE).color(t.text))
        .child(keycaps)
}

fn shortcuts_card(t: &Tokens) -> El {
    card("settings-shortcuts-card", t)
        .child(card_header(
            "settings-shortcuts-head",
            &COMMAND_ICON,
            "Atajos",
            t,
        ))
        .child(shortcut_row("Buscar y comandos", &["Ctrl", "K"], t))
        .child(shortcut_row("Cerrar ventanas", &["Esc"], t))
        .child(shortcut_row("Navegar", &["Tab"], t))
        .child(shortcut_row("Activar", &["Enter"], t))
}

fn meta_row(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    value: String,
    t: &Tokens,
) -> El {
    row()
        .key(key)
        .w_full()
        .h(30.0)
        .center_y()
        .gap(10.0)
        .child(
            el().size(30.0, 30.0)
                .radius(10.0)
                .fill(t.control_strong)
                .center()
                .child(icon(glyph, 15.0).color(t.text_secondary)),
        )
        .child(text(label).font(theme::CARD_TITLE).color(t.text))
        .child(el().grow(1.0))
        .child(
            text(&value)
                .font(theme::CAPTION)
                .color(t.text)
                .truncate()
                .help_when_truncated(value),
        )
}

fn data_card(t: &Tokens) -> El {
    card("settings-data-card", t)
        .child(card_header("settings-data-head", &INFO_ICON, "Datos", t))
        .child(meta_row(
            "settings-data-catalog",
            &LAYERS_ICON,
            "Catálogo",
            format!(
                "{} productos · {} categorías · {} negocios",
                catalog::products().len(),
                home::product_categories().len(),
                catalog::businesses().len()
            ),
            t,
        ))
        .child(meta_row(
            "settings-data-map",
            &MAP_PIN_ICON,
            "Mapa",
            "© OpenStreetMap".to_string(),
            t,
        ))
        .child(meta_row(
            "settings-data-version",
            &INFO_ICON,
            "Versión",
            format!("v{} · Rune", crate::updater::current_version()),
            t,
        ))
        .child(meta_row(
            "settings-data-license",
            &SHIELD_ICON,
            "Licencia",
            "MIT".to_string(),
            t,
        ))
}
