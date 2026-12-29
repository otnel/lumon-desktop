//! Ajustes — tema, perfil, sesión, atajos y datos.
//!
//! Single stacked column: every section is a full-width card whose settings
//! are label + description rows with the control aligned on the right,
//! separated by hairlines (like a preferences page).

use rune::{
    Align, Color, El, Icon, LineCap, Path, ScrollSpec, Shape, Side, TextStyle, canvas, col, el,
    icon, row, text, text_input,
};

use crate::State;
use crate::catalog;
use crate::home;
use crate::location;
use crate::icons::{
    CHECK_ICON, CHEVRON_DOWN_ICON, CHEVRON_LEFT_ICON, COMMAND_ICON, FLASK_ICON,
    INFO_ICON, LAYERS_ICON, LOCK_ICON, MONITOR_ICON, MOON_ICON, REPEAT_ICON, SEARCH_ICON,
    SHIELD_ICON, SLIDERS_ICON, SUN_ICON, TERMINAL_ICON, TRASH_ICON, USER_ICON,
};
use crate::map_tiles::{MapDetail, MapLayer};
use crate::rune_fx::{self, AuroraSpec};
use crate::theme::{self, AccentStyle, Appearance, ThemeStyle, Tokens};
use crate::toasts;
use crate::view::interactive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    Preferences,
    Session,
}

fn dismiss_reset(s: &mut State, tx: &mut rune::Tx) {
    let key = match s.disclosure.confirmation.take() {
        Some(Reset::Preferences) => "settings-reset-prefs",
        Some(Reset::Session) => "settings-clear-session",
        None => return,
    };
    tx.focus_when_shown(key, true);
}

fn close_font_picker(state: &mut State, tx: &mut rune::Tx) {
    state.font_picker_open = false;
    state.font_query.replace_text("");
    tx.focus_when_shown("settings-font-open", true);
}

fn confirm_reset(state: &mut State, tx: &mut rune::Tx) {
    let Some(reset) = state.disclosure.confirmation.take() else {
        return;
    };
    match reset {
        Reset::Preferences => {
            state.set_theme_style(ThemeStyle::Mono);
            state.set_appearance(Appearance::System);
            state.set_accent(AccentStyle::Terracota);
            state.reduce_motion = false;
            state.experimental_aurora = true;
            state.experimental_glass = true;
            state.experimental_metal = true;
            state.experimental_wow = true;
            state.developer_hud = false;
            state.renderer_mode = crate::persistence::RendererMode::Auto;
            state.font_family = crate::fonts::DEFAULT_FONT_FAMILY.to_string();
            state.font_picker_open = false;
            state.font_query.replace_text("");
            crate::fonts::apply(tx, crate::fonts::DEFAULT_FONT_FAMILY);
            state.map_layer = MapLayer::Minimal;
            state.map_detail = MapDetail::Neighborhood;
            state.map_auto_fit = true;
            state.map_sync_secs = 8;
            state.cloud.map_tile_key = None;
            state.updater.auto_check = true;
            state.user_location = None;
            state.explore_distance = 0;
            state.location_draft = Default::default();
            state.sort = 0;
            state.clear_favorites();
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
        }
        Reset::Session => {
            state.cart.clear();
            state.clear_favorites();
            state.orders.clear();
            state.recent.clear();
            crate::explore::clear_browsing_session(state);
            state.draft.replace_text("");
            state.pickup_address.replace_text("");
            state.chat_messages.clear();
            state.notifications.clear();
            state.notice_seq = 0;
            state.active_order = None;
            state.chat_collapsed = false;
            state.business_view = None;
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
            state.agency.incident_detail = None;
            state.agency.confirm_modal = None;
            state.font_picker_open = false;
            state.font_query.replace_text("");
            state.command_query.replace_text("");
            state.toasts.clear();
            toasts::push(
                state,
                tx,
                "Datos de sesión borrados",
                toasts::ToastKind::Info,
            );
        }
    }
    let focus_target = match reset {
        Reset::Preferences => "settings-reset-prefs",
        Reset::Session => "settings-clear-session",
    };
    tx.focus_when_shown(focus_target, true);
}

pub fn reset_dialog(reset: Reset, t: &Tokens) -> El {
    use crate::ui::{ButtonSize, ButtonTone, button_tx};
    let (title, description, action) = match reset {
        Reset::Session => (
            "¿Borrar datos de sesión?",
            "Se borrarán el carrito, los pedidos, los favoritos, los avisos, el historial y el chat. Esta acción no se puede deshacer.",
            "Borrar datos",
        ),
        Reset::Preferences => (
            "¿Restablecer preferencias?",
            "También perderás los favoritos y los datos locales de negocio y agencia. Esta acción no se puede deshacer.",
            "Restablecer",
        ),
    };
    let dialog = col()
        .key("settings-reset-dialog")
        .role("dialog")
        .label(title)
        .modal_tx(true, dismiss_reset)
        .on_escape(dismiss_reset)
        .w(440.0)
        .padding(22.0)
        .gap(16.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(16.0, 38.0, theme::shadow(t))
        .child(text(title).font(theme::SECTION_TITLE).color(t.text))
        .child(
            text(description)
                .font(theme::BODY)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(button_tx(
                    "settings-reset-cancel",
                    "Cancelar",
                    None,
                    ButtonTone::Secondary,
                    ButtonSize::Regular,
                    None,
                    t,
                    dismiss_reset,
                ))
                .child(button_tx(
                    "settings-confirm-reset",
                    action,
                    Some(&TRASH_ICON),
                    ButtonTone::Danger,
                    ButtonSize::Regular,
                    None,
                    t,
                    confirm_reset,
                )),
        );
    row()
        .key("settings-reset-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(dialog)
}

fn font_option_row(
    index: usize,
    option: &crate::fonts::FontOption,
    current: &str,
    t: &Tokens,
) -> El {
    let selected = current.eq_ignore_ascii_case(&option.name);
    let name = option.name.clone();
    let kind = if option.bundled {
        "Incluida"
    } else if option.monospace {
        "Sistema · Mono"
    } else {
        "Sistema"
    };
    let variants = match option.weights.len() {
        0 => String::new(),
        1 => "1 variante".to_string(),
        count => format!("{count} variantes"),
    };
    let meta = if variants.is_empty() {
        kind.to_string()
    } else {
        format!("{kind} · {variants}")
    };
    let mut row_el = row()
        .key(format!("settings-font-option-{index}"))
        .role("radio")
        .label(format!("Usar fuente {}", option.name))
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus)
        .w_full()
        .min_w(0.0)
        .h(42.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(if selected { t.accent_soft } else { t.panel })
        .border(1.0, if selected { t.accent_border } else { t.control_border })
        .border_layout()
        .hover(t.hover)
        .press(t.press)
        .hover_fill(if selected { t.accent_wash } else { t.control_strong })
        .press_fill(if selected { t.accent_wash } else { t.control_strong })
        .on_press(move |state: &mut State, tx: &mut rune::Tx| {
            crate::fonts::apply(tx, &name);
            state.font_family = name.clone();
            close_font_picker(state, tx);
        })
        .child(
            text(option.name.clone())
                .font(theme::CARD_TITLE)
                .color(t.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(meta)
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );
    if selected {
        row_el = row_el.child(icon(&CHECK_ICON, 14.0).color(t.accent_text));
    } else {
        row_el = row_el.child(el().size(14.0, 14.0));
    }
    interactive(row_el)
}

/// Font picker modal: searchable list of bundled and installed system families.
/// Choosing a row applies the family immediately and closes the modal.
pub fn font_picker_dialog(s: &State, t: &Tokens, window_h: f32) -> El {
    use crate::ui::{ButtonSize, ButtonTone, button_tx};

    let query = s.font_query.text.trim().to_lowercase();
    let matches: Vec<&crate::fonts::FontOption> = crate::fonts::available_fonts()
        .iter()
        .filter(|option| query.is_empty() || option.name.to_lowercase().contains(&query))
        .collect();
    let total = matches.len();
    let mut list = col()
        .key("settings-font-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(4.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(12.0);
    if matches.is_empty() {
        list = list.child(
            text(format!(
                "Sin fuentes para \"{}\".",
                s.font_query.text.trim()
            ))
            .key("settings-font-empty")
            .font(theme::CAPTION)
            .color(t.text_secondary)
            .wrap()
            .py(18.0),
        );
    } else {
        for (idx, option) in matches.iter().enumerate() {
            list = list.child(font_option_row(idx, option, &s.font_family, t));
        }
    }

    let current_option = crate::fonts::available_fonts()
        .iter()
        .find(|option| option.name.eq_ignore_ascii_case(&s.font_family));
    let variants_block = current_option.map(|option| {
        let mut chips = row().w_full().flex_wrap().gap(6.0);
        if option.weights.is_empty() {
            chips = chips.child(
                text("Sin variantes detectadas")
                    .font(theme::CAPTION)
                    .color(t.text_secondary),
            );
        } else {
            for &weight in &option.weights {
                chips = chips.child(
                    row()
                        .h(26.0)
                        .px(9.0)
                        .center()
                        .radius(7.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(crate::fonts::weight_label(weight))
                                .font(TextStyle::new(12.0, weight as f32).lh(16.0))
                                .color(t.text),
                        ),
                );
            }
        }
        col()
            .key("settings-font-variants")
            .w_full()
            .gap(6.0)
            .child(
                text(format!(
                    "Variantes de {} · se aplican automáticamente según el peso de cada texto",
                    option.name
                ))
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap(),
            )
            .child(chips)
    });

    let default_active = s
        .font_family
        .eq_ignore_ascii_case(crate::fonts::DEFAULT_FONT_FAMILY);
    let reset = button_tx(
        "settings-font-default",
        format!("Usar {}", crate::fonts::DEFAULT_FONT_FAMILY),
        Some(&REPEAT_ICON),
        ButtonTone::Secondary,
        ButtonSize::Compact,
        default_active.then_some("Ya usas la fuente predeterminada"),
        t,
        |state: &mut State, tx: &mut rune::Tx| {
            crate::fonts::apply(tx, crate::fonts::DEFAULT_FONT_FAMILY);
            state.font_family = crate::fonts::DEFAULT_FONT_FAMILY.to_string();
            close_font_picker(state, tx);
        },
    );
    let close = button_tx(
        "settings-font-close",
        "Cerrar",
        None,
        ButtonTone::Quiet,
        ButtonSize::Compact,
        None,
        t,
        close_font_picker,
    );
    let dialog_height = (window_h - 40.0).clamp(360.0, 620.0);
    let dialog = col()
        .key("settings-font-dialog")
        .role("dialog")
        .label("Elegir fuente")
        .w(560.0)
        .h(dialog_height)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(t.panel.alpha(0.90))
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 42.0, theme::shadow(t))
        .clip_rounded(crate::ui::DIALOG_RADIUS)
        .modal_tx(true, close_font_picker)
        .on_escape(close_font_picker)
        .padding(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text("Fuente de la interfaz")
                                .font(theme::SECTION_TITLE)
                                .color(t.text),
                        )
                        .child(
                            text(format!("Actual: {}", s.font_family))
                                .font(theme::CAPTION)
                                .color(t.text_secondary)
                                .truncate(),
                        ),
                )
                .child(close),
        )
        .child(
            row()
                .w_full()
                .h(42.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .radius(crate::ui::CONTROL_RADIUS)
                .fill(t.control)
                .border(1.0, t.control_border)
                .border_layout()
                .child(icon(&SEARCH_ICON, 15.0).color(t.text_secondary))
                .child(
                    text_input(&s.font_query, theme::BODY)
                        .key("settings-font-search")
                        .label("Buscar fuente")
                        .placeholder("Buscar fuente…", t.text_secondary)
                        .color(t.text)
                        .align_y(Align::Center)
                        .single_line()
                        .autofocus()
                        .focus_ring(1.5, 1.0, t.focus)
                        .grow(1.0)
                        .shrink()
                        .h(38.0)
                        .on_edit(|state: &mut State| &mut state.font_query),
                ),
        );
    let mut dialog = dialog;
    if let Some(variants) = variants_block {
        dialog = dialog.child(variants);
    }
    let dialog = dialog
        .child(list)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    text(format!("{total} fuentes"))
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                )
                .child(reset),
        );

    row()
        .key("settings-font-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(10.0))
        .fill(t.scrim)
        .child(dialog)
}

struct SettingsSection {
    label: &'static str,
    title: &'static str,
    subtitle: &'static str,
    group: &'static str,
    keywords: &'static str,
    new_group: bool,
}

const SETTINGS_SECTIONS: &[SettingsSection] = &[
    SettingsSection {
        label: "Preferencias",
        title: "Ajustes",
        subtitle: "Personaliza la apariencia, el mapa y el comportamiento de LUMON.",
        group: "General",
        keywords: "preferencias tema apariencia claro oscuro sistema movimiento animaciones fuente tipografia openmono inter space grotesk variantes estilo paleta color carbon crema terracota matcha cafe cobalto cobalt azul ultramar monocromo esmeralda atardecer violeta restablecer",
        new_group: false,
    },
    SettingsSection {
        label: "Mapa",
        title: "Mapa",
        subtitle: "Configura el estilo, seguimiento y ubicación del mapa.",
        group: "Mapa",
        keywords: "mapa estilo oscuro calles openstreetmap minimo seguir couriers mover libremente vista inicial amplia barrio cercana actualizar posiciones sincronizacion ubicacion",
        new_group: false,
    },
    SettingsSection {
        label: "Rendimiento",
        title: "Rendimiento",
        subtitle: "Elige el motor gráfico y consulta el uso de recursos.",
        group: "Gráficos",
        keywords: "rendimiento motor grafico renderizado actual gpu cpu automatico solo cpu nvidia memoria ram uso cuadros diagnostico",
        new_group: false,
    },
    SettingsSection {
        label: "Actualizaciones",
        title: "Actualizaciones",
        subtitle: "Mantén LUMON al día con versiones firmadas.",
        group: "Actualizaciones",
        keywords: "actualizaciones version estado buscar reiniciar instalar automaticas",
        new_group: true,
    },
    SettingsSection {
        label: "Seguridad",
        title: "Seguridad",
        subtitle: "Gestiona passkeys y el acceso a tu cuenta.",
        group: "Seguridad",
        keywords: "seguridad passkeys passkey abrir navegador cuenta acceso cifrado encriptacion cifrar proteger",
        new_group: false,
    },
    SettingsSection {
        label: "Perfil",
        title: "Perfil",
        subtitle: "Tu cuenta, cierre de sesión e introducción.",
        group: "Perfil",
        keywords: "perfil cuenta salir cerrar sesion cambiar introduccion ver",
        new_group: true,
    },
    SettingsSection {
        label: "Sesión",
        title: "Sesión",
        subtitle: "Restablece filtros, carrito y datos locales.",
        group: "Sesión",
        keywords: "sesion restablecer filtros limpiar carrito preferencias borrar datos",
        new_group: false,
    },
    SettingsSection {
        label: "Atajos",
        title: "Atajos",
        subtitle: "Atajos de teclado para moverte más rápido.",
        group: "Atajos",
        keywords: "atajos teclado ctrl k esc tab enter buscar comandos cerrar ventanas navegar activar",
        new_group: true,
    },
    SettingsSection {
        label: "Datos",
        title: "Datos",
        subtitle: "Versión, licencias y créditos de LUMON Desktop.",
        group: "Datos",
        keywords: "datos version licencia creditos catalogo mapa rune openstreetmap esri",
        new_group: false,
    },
    SettingsSection {
        label: "Personalización",
        title: "Personalización",
        subtitle: "Recomendaciones opcionales y datos de aprendizaje.",
        group: "Privacidad",
        keywords: "personalizacion recomendaciones aprendizaje consentimiento privacidad borrar datos opt-in",
        new_group: true,
    },
    SettingsSection {
        label: "Cifrado",
        title: "Cifrado",
        subtitle: "Protege la base de datos de tu flota con cifrado SQLCipher.",
        group: "Seguridad",
        keywords: "cifrado cifrar encriptacion encriptar sqlcipher base de datos proteger proteccion datos credencial credenciales windows fleet node flota clave llave activar desactivar",
        new_group: true,
    },
    SettingsSection {
        label: "Experimental",
        title: "Experimental",
        subtitle: "Exploraciones visuales Rune para llevar el diseño más lejos.",
        group: "Diseño Rune",
        keywords: "experimental experimento diseno rune aurora cristal glass calido mate metal wow cinematografico campo efectos animaciones explorar laboratorio",
        new_group: true,
    },
    SettingsSection {
        label: "Desarrollador",
        title: "Desarrollador",
        subtitle: "Inspección de Rune, motor gráfico y HUD de desarrollo.",
        group: "Desarrollador",
        keywords: "desarrollador developer debug hud diagnostico rune version tema motor inspeccion overlay rendimiento",
        new_group: true,
    },
];

fn section_icon(section: usize) -> &'static Icon {
    match section {
        0 => &SLIDERS_ICON,
        1 => &LAYERS_ICON,
        2 => &MONITOR_ICON,
        3 => &REPEAT_ICON,
        4 => &SHIELD_ICON,
        5 => &USER_ICON,
        6 => &TRASH_ICON,
        7 => &COMMAND_ICON,
        8 => &INFO_ICON,
        9 => &INFO_ICON,
        10 => &LOCK_ICON,
        11 => &FLASK_ICON,
        12 => &TERMINAL_ICON,
        _ => &INFO_ICON,
    }
}

fn settings_back_button(t: &Tokens) -> El {
    interactive(
        row()
            .key("settings-back")
            .role("button")
            .label("Volver a la app")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .h(36.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(9.0)
            .fill(t.canvas)
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control)
            .press_fill(t.control_strong)
            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                state.selected = 0;
                state.left_tab = 0;
                state.business_view = None;
                state.theme_menu_open = false;
                state.accent_menu_open = false;
                state.font_picker_open = false;
                state.font_query.replace_text("");
                state.settings_query.replace_text("");
                tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
            })
            .child(icon(&CHEVRON_LEFT_ICON, 15.0).color(t.text_secondary))
            .child(
                text("Volver a la app")
                    .font(theme::TAB_LABEL)
                    .color(t.text_secondary),
            ),
    )
}

fn settings_search_field(s: &State, t: &Tokens) -> El {
    row()
        .key("settings-search-row")
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(9.0)
        .fill(t.canvas)
        .focus_within_ring(1.5, 0.0, t.focus)
        .child(icon(&SEARCH_ICON, 15.0).color(t.text_secondary))
        .child(
            text_input(&s.settings_query, theme::BODY)
                .key("settings-search")
                .label("Buscar ajustes")
                .placeholder("Buscar", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .single_line()
                .grow(1.0)
                .shrink()
                .h(32.0)
                .on_edit(|state: &mut State| &mut state.settings_query),
        )
}

fn settings_nav_item(idx: usize, active: bool, t: &Tokens) -> El {
    let section = &SETTINGS_SECTIONS[idx];
    let mut row_el = row()
        .key(format!("settings-nav-{idx}"))
        .role("button")
        .label(format!("Abrir ajustes de {}", section.label))
        .checked(active)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus)
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(9.0)
        .center_y()
        .radius(9.0)
        .continuous_corners()
        .fill(if active {
            t.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if active {
            t.accent_border.alpha(0.65)
        } else {
            Color::TRANSPARENT
        })
        .border_layout()
        .hover(t.hover)
        .press(t.press)
        .hover_fill(if active { t.accent_wash } else { t.hover })
        .press_fill(t.control_strong)
        .on_press(move |state: &mut State, tx: &mut rune::Tx| {
            state.settings_section = idx;
            state.settings_query.replace_text("");
            tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
        })
        .child(
            el().size(26.0, 26.0)
                .shrink()
                .radius(8.0)
                .center()
                .fill(if active {
                    t.panel.alpha(0.55)
                } else {
                    t.control.alpha(0.65)
                })
                .border(1.0, if active {
                    t.accent_border.alpha(0.5)
                } else {
                    t.panel_border
                })
                .border_layout()
                .child(icon(section_icon(idx), 14.0).color(if active {
                    t.accent_text
                } else {
                    t.text_secondary
                })),
        )
        .child(
            text(section.label)
                .font(theme::NAV_LABEL)
                .color(if active { t.accent_text } else { t.text_secondary })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if active {
        row_el = row_el.child(
            el().key(format!("settings-nav-indicator-{idx}"))
                .absolute(0.0, 11.0)
                .size(2.0, 14.0)
                .radius(1.0)
                .fill(t.accent_indicator),
        );
    }
    let item = interactive(row_el);
    if section.new_group {
        // Group spacing lives outside the pill so its 36 px hit area, icon tile
        // and label stay vertically centred; never pad the fixed-height row.
        col().w_full().pt(10.0).child(item)
    } else {
        item
    }
}

fn settings_section_body(
    s: &State,
    t: &Tokens,
    adapter: Option<&rune::AdapterInfo>,
    active: Option<usize>,
    window_w: f32,
) -> El {
    let Some(idx) = active else {
        return col()
            .key("settings-empty")
            .w_full()
            .gap(8.0)
            .child(
                text("Sin ajustes que coincidan")
                    .font(theme::CARD_TITLE)
                    .color(t.text),
            )
            .child(
                text("Prueba con otra palabra o borra la búsqueda.")
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .wrap(),
            );
    };
    let section = &SETTINGS_SECTIONS[idx];
    let card_el = match idx {
        0 => theme_card(s, t, window_w),
        1 => map_card(s, t),
        2 => renderer_card(s, adapter, t),
        3 => update_card(s, t),
        4 => security_card(s, t),
        5 => profile_card(s, t),
        6 => session_card(s, t),
        7 => shortcuts_card(t),
        8 => data_card(s, t),
        9 => personalization_card(s, t),
        10 => protection_card(s, t),
        11 => experimental_card(s, t),
        12 => developer_card(s, adapter, t),
        _ => protection_card(s, t),
    };
    col()
        .key("settings-group")
        .w_full()
        .gap(8.0)
        .child(
            text(section.group)
                .key("settings-group-title")
                .font(theme::CARD_TITLE)
                .color(t.text),
        )
        .child(card_el)
}

/// Full-page Ajustes layout: inner settings navigation on the left (Back to
/// app, search, grouped categories) and one section card on the right.
pub fn settings_page(
    s: &State,
    t: &Tokens,
    adapter: Option<&rune::AdapterInfo>,
    window_w: f32,
) -> El {
    let query = s.settings_query.text.trim().to_lowercase();
    let matches: Vec<usize> = (0..SETTINGS_SECTIONS.len())
        .filter(|&idx| {
            if query.is_empty() {
                return true;
            }
            let section = &SETTINGS_SECTIONS[idx];
            section.label.to_lowercase().contains(&query)
                || section.title.to_lowercase().contains(&query)
                || section.subtitle.to_lowercase().contains(&query)
                || section.keywords.contains(&query)
        })
        .collect();
    let current = s.settings_section.min(SETTINGS_SECTIONS.len() - 1);
    let active = if query.is_empty() || matches.contains(&current) {
        Some(current)
    } else {
        matches.first().copied()
    };

    let mut nav_list = col()
        .key("settings-nav-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(2.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(12.0);
    if matches.is_empty() {
        nav_list = nav_list.child(
            text("Sin resultados")
                .key("settings-nav-empty")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .px(10.0)
                .py(8.0),
        );
    } else {
        for &idx in &matches {
            nav_list = nav_list.child(settings_nav_item(idx, Some(idx) == active, t));
        }
    }
    let nav = col()
        .key("settings-nav")
        .w(252.0)
        .h_full()
        .shrink()
        .min_h(0.0)
        .gap(6.0)
        .child(settings_back_button(t))
        .child(settings_search_field(s, t))
        .child(nav_list);

    let summary = format!(
        "{} · {}",
        s.theme_style.label(),
        s.appearance.label()
    );
    let (title, subtitle) = match active {
        Some(idx) => {
            let section = &SETTINGS_SECTIONS[idx];
            (section.title, section.subtitle)
        }
        None => (
            "Ajustes",
            "No hay ajustes que coincidan con la búsqueda.",
        ),
    };
    let header = row()
        .key("settings-header")
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(text(title).font(theme::SECTION_TITLE).color(t.text))
                .child(
                    text(subtitle)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        )
        .child(
            row()
                .h(28.0)
                .px(10.0)
                .gap(6.0)
                .radius(14.0)
                .shrink()
                .center_y()
                .fill(t.panel.alpha(0.88))
                .border(1.0, t.panel_border)
                .border_layout()
                .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent_indicator))
                .child(
                    text(summary)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate(),
                ),
        );
    let scroll = col()
        .key("settings-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .pb(32.0)
        .gap(12.0)
        .child(settings_section_body(s, t, adapter, active, window_w));
    let content = col()
        .key("settings-content")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(12.0)
        .child(header)
        .child(scroll);

    row()
        .key("settings-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(if s.experimental_aurora {
            t.canvas.alpha(0.38)
        } else {
            t.canvas
        })
        .px(28.0)
        .pt(12.0)
        .pb(12.0)
        .gap(28.0)
        .child(nav)
        .child(content)
}

fn card(key: &'static str, t: &Tokens) -> El {
    // Flat matte surface: a crisp hairline instead of a drop shadow that the
    // scroll viewport would clip at the left/right/top edges.
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .px(16.0)
        .py(4.0)
        .gap(0.0)
        .radius(14.0)
        .continuous_corners()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
}

fn hairline(key: &'static str, t: &Tokens) -> El {
    el().key(key).w_full().h(1.0).fill(t.panel_border)
}

/// A preferences row: label + description on the left, control on the right.
fn setting_row_el(
    key: &'static str,
    title: impl Into<String>,
    description: El,
    control: El,
    t: &Tokens,
) -> El {
    row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .center_y()
        .justify_between()
        .gap(18.0)
        .py(9.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.into())
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
                .child(description),
        )
        .child(control)
}

fn setting_desc(description: impl Into<String>, t: &Tokens) -> El {
    text(description.into())
        .font(theme::CAPTION)
        .color(t.text_secondary)
        .wrap()
}

fn setting_row(
    key: &'static str,
    title: impl Into<String>,
    description: impl Into<String>,
    control: El,
    t: &Tokens,
) -> El {
    setting_row_el(key, title, setting_desc(description, t), control, t)
}

/// A stacked block row used when the control needs the full card width.
fn setting_block(
    key: &'static str,
    title: impl Into<String>,
    description: impl Into<String>,
    control: El,
    t: &Tokens,
) -> El {
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .py(8.0)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.into())
                        .font(theme::CARD_TITLE)
                        .color(t.text),
                )
                .child(setting_desc(description, t)),
        )
        .child(control)
}

fn setting_value(value: String, t: &Tokens) -> El {
    text(value.clone())
        .font(theme::CARD_TITLE)
        .color(t.text)
        .max_w(360.0)
        .truncate()
        .help_when_truncated(value)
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
        .h(32.0)
        .px(12.0)
        .gap(6.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .continuous_corners()
        .center_y()
        .fill(t.control)
        .border(1.0, t.control_border)
        .border_layout();
    let mut button = if enabled {
        crate::rune_fx::plastic(interactive(
            base.focusable(true)
            .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .hover(t.hover)
                .press(t.press)
                .hover_fill(if destructive {
                    t.danger_soft
                } else {
                    t.control_strong
                })
                .press_fill(t.control_strong)
                .on_press(on_press),
        ))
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
    let sidebar_line = || el().h(2.0).w_full().radius(1.0).fill(p.text_secondary);
    let dot = || el().size(5.0, 5.0).radius(2.5).fill(p.accent);
    let short_line = || el().h(2.0).w(7.0).radius(1.0).fill(p.text_secondary);
    col()
        .grow(1.0)
        .min_w(0.0)
        .h(46.0)
        .radius(9.0)
        .fill(p.canvas)
        .border(1.0, p.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .h_full()
                .min_w(0.0)
                .padding(3.0)
                .gap(3.0)
                .child(
                    col()
                        .w(12.0)
                        .h_full()
                        .px(1.0)
                        .py(2.0)
                        .gap(3.0)
                        .child(row().w_full().justify_center().child(dot()))
                        .child(sidebar_line())
                        .child(row().w_full().justify_center().child(short_line())),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .padding(4.0)
                        .gap(3.0)
                        .justify_center()
                        .radius(6.0)
                        .linear_gradient(2.2, [(0.0, p.hero_from), (1.0, p.panel)])
                        .border(1.0, p.panel_border)
                        .border_layout()
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(3.0)
                                .child(el().h(3.0).w(3.0).radius(1.5).fill(p.accent))
                                .child(el().h(2.5).grow(1.0).radius(1.25).fill(p.text_secondary)),
                        )
                        .child(el().h(2.5).w_full().radius(1.25).fill(p.control_strong))
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(3.0)
                                .child(
                                    el().h(5.0)
                                        .w(13.0)
                                        .radius(2.5)
                                        .fill(p.accent_soft)
                                        .border(1.0, p.accent_border)
                                        .border_layout(),
                                )
                                .child(el().h(2.5).grow(1.0).min_w(0.0).radius(1.25).fill(p.control_strong))
                                .child(el().size(6.0, 6.0).radius(3.0).fill(p.accent)),
                        ),
                ),
        )
}

fn segmented_track(
    key: &'static str,
    label: &'static str,
    children: Vec<El>,
    t: &Tokens,
) -> El {
    let mut track = row()
        .key(key)
        .role("radiogroup")
        .label(label)
        .h(34.0)
        .shrink()
        .padding(3.0)
        .gap(2.0)
        .radius(12.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout();
    for child in children {
        track = track.child(child);
    }
    track
}

fn segment_button(
    key: &'static str,
    label: &'static str,
    aria: impl Into<String>,
    help: Option<&'static str>,
    glyph: Option<&'static Icon>,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if selected {
        t.accent_text
    } else {
        t.text_secondary
    };
    let mut base = row()
        .key(key)
        .role("radio")
        .label(aria.into())
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus)
        .grow(1.0)
        .h(28.0)
        .min_w(0.0)
        .gap(5.0)
        .radius(9.0)
        .continuous_corners()
        .center()
        .fill(if selected { t.accent_soft } else { t.control })
        .border(1.0, if selected { t.accent_border } else { t.control_border })
        .border_layout()
        .shadow(1.0, 4.0, theme::shadow(t).alpha(if selected { 0.55 } else { 0.30 }))
        .hover(t.hover)
        .press(t.press)
        .hover_fill(if selected {
            t.accent_wash
        } else {
            t.control_strong
        })
        .press_fill(if selected { t.accent_wash } else { t.control_strong })
        .on_press(move |state: &mut State, _tx: &mut rune::Tx| on_press(state));
    if let Some(help) = help {
        base = base.help(help);
    }
    if let Some(glyph) = glyph {
        base = base.child(icon(glyph, 13.0).color(fg));
    }
    base.child(
        text(label)
            .font(theme::TAB_LABEL)
            .color(fg)
            .truncate(),
    )
}

fn theme_swatch(
    key: &'static str,
    style: ThemeStyle,
    selected: bool,
    compact: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let mark = if selected {
        el().size(16.0, 16.0)
            .radius(8.0)
            .center()
            .shrink()
            .fill(t.accent_soft)
            .border(1.0, t.accent_border)
            .border_layout()
            .child(icon(&CHECK_ICON, 10.0).color(t.accent_text))
    } else {
        el().size(16.0, 16.0)
            .radius(8.0)
            .shrink()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
    };
    let label = style.label();

    col()
        .key(key)
        .role("radio")
        .label(format!("Tema {label}"))
        .help(style.description())
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus)
        .grow(1.0)
        .min_w(106.0)
        .gap(7.0)
        .padding(7.0)
        .radius(14.0)
        .continuous_corners()
        .fill(if selected { t.accent_soft } else { t.panel.alpha(0.86) })
        .border(1.0, if selected { t.accent_border } else { t.panel_border })
        .border_layout()
        .hover(t.hover)
        .press(t.press)
        .hover_fill(if selected { t.accent_wash } else { t.control_strong })
        .press_fill(if selected { t.accent_wash } else { t.control_strong })
        .on_press(on_press)
        .child(
            row()
                .key("theme-swatch-previews")
                .inert()
                .w_full()
                .gap(4.0)
                .child(mini_theme_panel(true, style))
                .child(mini_theme_panel(false, style)),
        )
        .child(if compact {
            // Compact widths drop the trailing check disc so the 5-up row keeps
            // full theme names legible even with wider monospace faces.
            row()
                .w_full()
                .min_w(0.0)
                .center_y()
                .child(
                    text(label)
                        .font(theme::CARD_TITLE)
                        .color(if selected { t.accent_text } else { t.text })
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
        } else {
            row()
                .w_full()
                .min_w(0.0)
                .center_y()
                .gap(4.0)
                .child(
                    text(label)
                        .font(theme::CARD_TITLE)
                        .color(if selected { t.accent_text } else { t.text })
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(mark)
        })
}

fn accent_swatch(
    accent: AccentStyle,
    selected: bool,
    style: ThemeStyle,
    dark: bool,
    t: &Tokens,
) -> El {
    let preview = theme::tokens_with_accent(dark, style, accent);
    let dot = el()
        .size(20.0, 20.0)
        .radius(10.0)
        .shrink()
        .center()
        .fill(theme::accent_swatch(dark, accent))
        .border(1.0, t.text.alpha(0.16))
        .border_layout();
    let dot = if selected {
        dot.child(icon(&CHECK_ICON, 11.0).color(preview.on_accent))
    } else {
        dot
    };
    interactive(
        row()
            .key(format!("accent-{}", accent.key()))
            .role("radio")
            .label(format!("Acento {}", accent.label()))
            .help(accent.description())
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .grow(1.0)
            .min_w(0.0)
            .h(36.0)
            .px(8.0)
            .gap(6.0)
            .radius(18.0)
            .continuous_corners()
            .center_y()
            .fill(if selected { t.control_strong } else { t.panel })
            .border(
                1.0,
                if selected {
                    preview.accent_indicator
                } else {
                    t.panel_border
                },
            )
            .border_layout()
            .hover(t.hover)
            .hover_fill(if selected { t.control_strong } else { t.control })
            .press(t.press)
            .on_press(move |state: &mut State| state.set_accent(accent))
            .child(dot)
            .child(
                text(accent.label())
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.text } else { t.text_secondary }),
            ),
    )
}

fn theme_option_key(style: ThemeStyle) -> &'static str {
    match style {
        ThemeStyle::Mono => "theme-mono",
        ThemeStyle::Color => "theme-color",
        ThemeStyle::Emerald => "theme-emerald",
        ThemeStyle::Sunset => "theme-sunset",
        ThemeStyle::Violet => "theme-violet",
        ThemeStyle::Cobalt => "theme-cobalt",
        ThemeStyle::Gray => "theme-gray",
    }
}

/// Small dark/light preview pair shown inside the theme dropdown menu.
fn theme_menu_swatch(style: ThemeStyle) -> El {
    let dark = theme::tokens(true, style);
    let light = theme::tokens(false, style);
    row()
        .gap(3.0)
        .shrink()
        .child(
            el().size(16.0, 18.0)
                .radius(4.0)
                .center()
                .fill(dark.canvas)
                .border(1.0, dark.panel_border)
                .border_layout()
                .child(el().size(5.0, 5.0).radius(2.5).fill(dark.accent)),
        )
        .child(
            el().size(16.0, 18.0)
                .radius(4.0)
                .center()
                .fill(light.canvas)
                .border(1.0, light.panel_border)
                .border_layout()
                .child(el().size(5.0, 5.0).radius(2.5).fill(light.accent)),
        )
}

fn theme_dropdown_button(s: &State, t: &Tokens) -> El {
    let open = s.theme_menu_open;
    interactive(
        row()
            .key("settings-theme-dropdown")
            .role("button")
            .label(format!("Elegir tema, actual: {}", s.theme_style.label()))
            .help("Abrir selector de tema")
            .has_popup(rune::HasPopup::Menu)
            .controls("theme-dropdown-menu")
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w(232.0)
            .h(36.0)
            .px(10.0)
            .gap(8.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .justify_between()
            .fill(if open { t.control_strong } else { t.control })
            .border(1.0, if open { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.theme_menu_open = !state.theme_menu_open;
                state.accent_menu_open = false;
            })
            .child(
                row()
                    .gap(8.0)
                    .min_w(0.0)
                    .center_y()
                    .child(theme_menu_swatch(s.theme_style))
                    .child(
                        text(s.theme_style.label())
                            .font(theme::TAB_LABEL)
                            .color(t.text)
                            .truncate(),
                    ),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 14.0).color(t.text_secondary)),
    )
}

fn accent_dropdown_button(s: &State, t: &Tokens) -> El {
    let open = s.accent_menu_open;
    let dark = t.canvas.luminance() < 0.5;
    interactive(
        row()
            .key("settings-accent-dropdown")
            .role("button")
            .label(format!("Elegir color de acento, actual: {}", s.accent.label()))
            .help("Abrir selector de color de acento")
            .has_popup(rune::HasPopup::Menu)
            .controls("accent-dropdown-menu")
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w(232.0)
            .h(36.0)
            .px(10.0)
            .gap(8.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .justify_between()
            .fill(if open { t.control_strong } else { t.control })
            .border(1.0, if open { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.accent_menu_open = !state.accent_menu_open;
                state.theme_menu_open = false;
            })
            .child(
                row()
                    .gap(8.0)
                    .min_w(0.0)
                    .center_y()
                    .child(
                        el().size(18.0, 18.0)
                            .radius(9.0)
                            .shrink()
                            .fill(theme::accent_swatch(dark, s.accent))
                            .border(1.0, t.text.alpha(0.16))
                            .border_layout(),
                    )
                    .child(
                        text(s.accent.label())
                            .font(theme::TAB_LABEL)
                            .color(t.text)
                            .truncate(),
                    ),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 14.0).color(t.text_secondary)),
    )
}

/// Transparent outside-click catcher mounted under the open theme/accent menu.
pub(crate) fn dropdown_dismiss_layer(t: &Tokens) -> El {
    el().key("settings-dropdown-dismiss")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(t.canvas.alpha(0.001))
        .on_press(|state: &mut State| {
            state.theme_menu_open = false;
            state.accent_menu_open = false;
        })
}

/// Anchored list popover for the open theme or accent dropdown.
pub(crate) fn dropdown_menu(s: &State, t: &Tokens) -> El {
    if s.theme_menu_open {
        let mut menu = col()
            .key("theme-dropdown-menu")
            .role("menu")
            .label("Elegir tema")
            .anchored("settings-theme-dropdown", Side::Bottom, Align::End, 6.0)
            .w(292.0)
            .padding(6.0)
            .gap(2.0)
            .radius(16.0)
            .continuous_corners()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .shadow(10.0, 28.0, theme::shadow(t).alpha(0.55));
        for style in ThemeStyle::ALL {
            let selected = s.theme_style == style;
            let key = theme_option_key(style);
            let label = style.label();
            menu = menu.child(interactive(
                row()
                    .key(key)
                    .role("menuitemradio")
                    .label(format!("Tema {label}"))
                    .help(style.description())
                    .checked(selected)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .w_full()
                    .h(42.0)
                    .px(8.0)
                    .gap(9.0)
                    .radius(10.0)
                    .center_y()
                    .fill(if selected { t.accent_soft } else { t.panel })
                    .border(1.0, if selected { t.accent_border } else { t.panel })
                    .border_layout()
                    .hover(t.hover)
                    .hover_fill(if selected { t.accent_wash } else { t.hover })
                    .press(t.press)
                    .on_press(move |state: &mut State| {
                        state.set_theme_style(style);
                        state.theme_menu_open = false;
                        state.accent_menu_open = false;
                    })
                    .child(theme_menu_swatch(style))
                    .child(
                        text(label.to_string())
                            .font(theme::TAB_LABEL)
                            .color(if selected { t.accent_text } else { t.text })
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(if selected {
                        icon(&CHECK_ICON, 14.0).color(t.accent_text)
                    } else {
                        el().size(14.0, 14.0)
                    }),
            ));
        }
        menu
    } else {
        let dark = t.canvas.luminance() < 0.5;
        let mut menu = col()
            .key("accent-dropdown-menu")
            .role("menu")
            .label("Elegir color de acento")
            .anchored("settings-accent-dropdown", Side::Bottom, Align::End, 6.0)
            .w(252.0)
            .padding(6.0)
            .gap(2.0)
            .radius(16.0)
            .continuous_corners()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .shadow(10.0, 28.0, theme::shadow(t).alpha(0.55));
        for accent in AccentStyle::ALL {
            let selected = s.accent == accent;
            let key = format!("accent-{}", accent.key());
            let label = accent.label();
            menu = menu.child(interactive(
                row()
                    .key(key)
                    .role("menuitemradio")
                    .label(format!("Acento {label}"))
                    .help(accent.description())
                    .checked(selected)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 2.0, t.focus)
                    .w_full()
                    .h(38.0)
                    .px(8.0)
                    .gap(9.0)
                    .radius(10.0)
                    .center_y()
                    .fill(if selected { t.accent_soft } else { t.panel })
                    .border(1.0, if selected { t.accent_border } else { t.panel })
                    .border_layout()
                    .hover(t.hover)
                    .hover_fill(if selected { t.accent_wash } else { t.hover })
                    .press(t.press)
                    .on_press(move |state: &mut State| {
                        state.set_accent(accent);
                        state.theme_menu_open = false;
                        state.accent_menu_open = false;
                    })
                    .child(
                        el().size(18.0, 18.0)
                            .radius(9.0)
                            .shrink()
                            .fill(theme::accent_swatch(dark, accent))
                            .border(1.0, t.text.alpha(0.16))
                            .border_layout(),
                    )
                    .child(
                        text(label.to_string())
                            .font(theme::TAB_LABEL)
                            .color(if selected { t.accent_text } else { t.text })
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(if selected {
                        icon(&CHECK_ICON, 14.0).color(t.accent_text)
                    } else {
                        el().size(14.0, 14.0)
                    }),
            ));
        }
        menu
    }
}

/// Live preview of the current theme: an animated Rune aurora field under a
/// panel veil, with real token-coloured sample controls. Purely visual.
fn theme_preview(s: &State, t: &Tokens) -> El {
    let animated = !s.reduce_motion;
    let boost = if s.experimental_wow { 1.28 } else { 1.0 };
    let aurora = if s.experimental_aurora {
        rune_fx::aurora(
            AuroraSpec::new(
                [
                    t.hero_from,
                    t.panel,
                    rune_fx::aurora_hue(t, s.theme_style),
                    t.canvas,
                ],
                0.78 * boost,
                animated,
            )
            .speed(if s.experimental_wow { 0.28 } else { 0.18 })
            .seed(2.1),
        )
    } else {
        el().inert().fill(t.hero_from).linear_gradient(
            1.5,
            [(0.0, t.hero_from), (0.6, t.panel), (1.0, t.canvas)],
        )
    }
    .key("theme-preview-aurora")
    .absolute(0.0, 0.0)
    .w_full()
    .h_full();

    let veil = el()
        .key("theme-preview-veil")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            1.35,
            [
                (0.0, t.panel.alpha(0.95)),
                (0.46, t.panel.alpha(0.86)),
                (0.72, t.panel.alpha(0.28)),
                (1.0, t.panel.alpha(0.02)),
            ],
        );

    let mode = if t.canvas.luminance() < 0.5 {
        "Oscuro"
    } else {
        "Claro"
    };

    let sample_button = rune_fx::plastic(
        row()
        .h(34.0)
        .px(14.0)
        .radius(10.0)
        .center_y()
        .justify_center()
        .fill(t.accent)
        .border(1.0, t.accent_border)
        .border_layout()
        .child(text("Explorar").font(theme::TAB_LABEL).color(t.on_accent)),
    );
    let sample_button = if s.experimental_metal {
        rune_fx::metal_frame(sample_button, 10.0, false, t, false)
    } else {
        sample_button
    };

    let sample_pill = row()
        .h(30.0)
        .px(12.0)
        .radius(15.0)
        .center_y()
        .justify_center()
        .fill(t.accent_soft)
        .border(1.0, t.accent_border)
        .border_layout()
        .child(
            text("Cerca de ti")
                .font(theme::TAB_LABEL)
                .color(t.accent_text),
        );

    let sample_field = row()
        .h(34.0)
        .px(10.0)
        .radius(10.0)
        .center_y()
        .gap(6.0)
        .fill(t.panel)
        .border(1.0, t.control_border)
        .border_layout()
        .child(icon(&SEARCH_ICON, 13.0).color(t.text_secondary))
        .child(
            text("Buscar en tu barrio")
                .font(theme::TAB_LABEL)
                .color(t.text_secondary),
        );

    let sample_status = row()
        .h(24.0)
        .px(9.0)
        .radius(12.0)
        .center_y()
        .gap(5.0)
        .fill(t.success_soft)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.success))
        .child(text("Listo").font(theme::CHIP_SUB).color(t.success));

    let curve_path = Path::new()
        .move_to([0.0, 60.0])
        .cubic_to([48.0, 22.0], [86.0, 60.0], [128.0, 34.0])
        .cubic_to([170.0, 8.0], [208.0, 52.0], [252.0, 28.0])
        .cubic_to([292.0, 6.0], [330.0, 40.0], [372.0, 20.0]);
    let curve = canvas(
        Shape::new()
            .stroke_path(&curve_path, 2.0, LineCap::Round, t.accent_text.alpha(0.55)),
    )
    .key("theme-preview-curve")
    .inert()
    .pin(Some(6.0), Some(12.0), None, None)
    .size(286.0, 58.0);

    let glass_mark = if s.experimental_metal {
        rune_fx::brand_orb(26.0, t, s.theme_style, false)
    } else {
        el().size(26.0, 26.0)
            .radius(13.0)
            .fill(t.accent_soft)
            .border(1.0, t.accent_border)
            .border_layout()
            .center()
            .child(el().size(7.0, 7.0).radius(3.5).fill(t.accent_indicator))
    };
    let glass_card = row()
        .key("theme-preview-glass")
        .inert()
        .pin(None, Some(12.0), Some(12.0), None)
        .w(188.0)
        .h(58.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(12.0)
        .continuous_corners()
        .fill(if s.experimental_glass {
            t.panel.alpha(0.70)
        } else {
            t.panel
        })
        .border(1.0, t.control_border)
        .border_layout()
        .shadow(4.0, 12.0, theme::shadow(t))
        .child(glass_mark)
        .child(
            col()
                .min_w(0.0)
                .gap(1.0)
                .child(text("Cristal Rune").font(theme::CHIP_TITLE).color(t.text))
                .child(
                    text("Fondo desenfocado")
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary),
                ),
        );
    let glass_card = if s.experimental_glass {
        glass_card.backdrop_blur(rune::BackdropBlur::new(10.0).saturate(1.35).contrast(1.02))
    } else {
        glass_card
    };

    let headline = text("Tu barrio, a tu manera")
        .font(theme::PANEL_TITLE)
        .color(t.text);
    let headline = if s.experimental_wow {
        rune_fx::holo_text(headline, t, false, 0.8)
    } else {
        headline
    };
    let preview = col()
        .key("theme-preview")
        .inert()
        .w_full()
        .min_w(0.0)
        .h(140.0)
        .radius(16.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .clip_rounded(16.0)
        .child(aurora)
        .child(veil)
        .child(curve)
        .child(glass_card)
        .child(
            col()
                .key("theme-preview-content")
                .w_full()
                .h_full()
                .padding(12.0)
                .gap(5.0)
                .justify_center()
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(
                            text("Vista previa")
                                .font(theme::CAPTION)
                                .color(t.text_secondary),
                        )
                        .child(el().size(5.0, 5.0).radius(2.5).fill(t.accent_indicator))
                        .child(
                            text(format!("{} · {}", s.theme_style.label(), mode))
                                .font(theme::CAPTION)
                                .color(t.text_secondary),
                        ),
                )
                .child(headline)
                .child(
                    row()
                        .pt(4.0)
                        .flex_wrap()
                        .gap(8.0)
                        .child(sample_button)
                        .child(sample_pill)
                        .child(sample_status),
                )
                .child(row().pt(2.0).child(sample_field)),
        );
    let preview = if s.experimental_metal {
        rune_fx::metal_frame(preview, 16.0, true, t, false)
    } else {
        preview
    };
    preview
}

fn map_layer_key(layer: MapLayer) -> &'static str {
    match layer {
        MapLayer::Minimal => "settings-map-layer-minimal",
        MapLayer::Dark => "settings-map-layer-dark",
        MapLayer::Streets => "settings-map-layer-streets",
        MapLayer::Standard => "settings-map-layer-standard",
    }
}

fn map_detail_key(detail: MapDetail) -> &'static str {
    match detail {
        MapDetail::Wide => "settings-map-detail-wide",
        MapDetail::Neighborhood => "settings-map-detail-neighborhood",
        MapDetail::Close => "settings-map-detail-close",
    }
}

fn map_sync_key(secs: u8) -> &'static str {
    match secs {
        5 => "settings-map-sync-5",
        8 => "settings-map-sync-8",
        20 => "settings-map-sync-20",
        _ => "settings-map-sync-manual",
    }
}

fn map_card(s: &State, t: &Tokens) -> El {
    let layer_pills = MapLayer::ALL
        .iter()
        .map(|&layer| {
            segment_button(
                map_layer_key(layer),
                layer.label(),
                format!("{} · {}", layer.label(), layer.hint()),
                Some(layer.hint()),
                None,
                s.map_layer == layer,
                t,
                move |state: &mut State| {
                    state.map_layer = layer;
                    state.merchant.map_zoom =
                        state.merchant.map_zoom.min(layer.max_display_zoom());
                    state.cloud.map_tile_key = None;
                    crate::cloud::ensure_map(state);
                },
            )
        })
        .collect();
    let layer_control = segmented_track("map-layer-pills", "Estilo del mapa", layer_pills, t).w(440.0);

    let detail_pills = MapDetail::ALL
        .iter()
        .map(|&detail| {
            segment_button(
                map_detail_key(detail),
                detail.label(),
                format!("{} · Zoom automático del mapa", detail.label()),
                Some("Zoom automático del mapa"),
                None,
                s.map_detail == detail,
                t,
                move |state: &mut State| {
                    state.map_detail = detail;
                    if state.map_auto_fit {
                        state.agency.map_center = None;
                        state.agency.map_zoom = None;
                        state.agency.map_drag_start = None;
                    } else if state.agency.map_center.is_some() {
                        state.agency.map_zoom = Some(detail.fallback_zoom());
                    }
                    crate::cloud::ensure_map(state);
                },
            )
        })
        .collect();
    let detail_control = segmented_track("map-detail-pills", "Vista del mapa", detail_pills, t).w(330.0);

    let follow_control = segmented_track(
        "map-follow-pills",
        "Seguimiento",
        vec![
            segment_button(
                "settings-map-follow-live",
                "Seguir a los couriers",
                "Seguir a los couriers · La vista se ajusta sola para mostrar a todos",
                Some("La vista se ajusta sola para mostrar a todos"),
                None,
                s.map_auto_fit,
                t,
                |state: &mut State| {
                    state.map_auto_fit = true;
                    state.agency.map_center = None;
                    state.agency.map_zoom = None;
                    state.agency.map_drag_start = None;
                    crate::cloud::ensure_map(state);
                },
            ),
            segment_button(
                "settings-map-follow-manual",
                "Mover libremente",
                "Mover libremente · Tú controlas la vista",
                Some("Tú controlas la vista"),
                None,
                !s.map_auto_fit,
                t,
                |state: &mut State| {
                    let (lat, lng, zoom) = crate::agency::map_view(state);
                    state.map_auto_fit = false;
                    state.agency.map_center = Some((lat, lng));
                    state.agency.map_zoom = Some(zoom);
                    crate::cloud::ensure_map(state);
                },
            ),
        ],
        t,
    )
    .w(340.0);

    let sync_pills = [(5u8, "5 s"), (8, "8 s"), (20, "20 s"), (0, "Solo con Actualizar")]
        .into_iter()
        .map(|(secs, label)| {
            segment_button(
                map_sync_key(secs),
                label,
                format!("{label} · Cada cuánto se actualiza la posición"),
                Some("Cada cuánto se actualiza la posición de los couriers"),
                None,
                s.map_sync_secs == secs,
                t,
                move |state: &mut State| {
                    state.map_sync_secs = secs;
                    state.fleet.trail_last_ms = Some(0);
                },
            )
        })
        .collect();
    let sync_control = segmented_track("map-sync-pills", "Actualizar posiciones", sync_pills, t).w(440.0);

    let advanced = pill(
        "settings-map-advanced",
        if s.map_advanced_open {
            "Ocultar opciones del mapa"
        } else {
            "Más opciones del mapa"
        },
        "Mostrar u ocultar opciones avanzadas del mapa",
        None,
        t.text_secondary,
        false,
        true,
        None,
        t,
        |state: &mut State, _tx: &mut rune::Tx| {
            state.map_advanced_open = !state.map_advanced_open;
        },
    );
    let mut body = col()
        .w_full()
        .min_w(0.0)
        .gap(0.0)
        .child(setting_row(
            "settings-map-layer",
            "Estilo del mapa",
            "Aspecto visual del mapa y sus etiquetas.",
            layer_control,
            t,
        ));
    if s.role == crate::Role::CourierAdmin {
        body = body
            .child(hairline("settings-map-divider-layer", t))
            .child(setting_row(
                "settings-map-follow",
                "Seguir a los couriers",
                "Ajusta la vista para mostrar a todo el equipo o muévete libremente.",
                follow_control,
                t,
            ))
            .child(hairline("settings-map-divider-follow", t))
            .child(setting_row(
                "settings-map-advanced-row",
                "Opciones del mapa",
                "Vista inicial, frecuencia de actualización y tu ubicación.",
                advanced,
                t,
            ));
        if s.map_advanced_open {
            body = body
                .child(hairline("settings-map-divider-advanced", t))
                .child(setting_row(
                    "settings-map-detail",
                    "Vista inicial",
                    "Zoom automático al abrir el mapa.",
                    detail_control,
                    t,
                ))
                .child(hairline("settings-map-divider-detail", t))
                .child(setting_row(
                    "settings-map-sync",
                    "Actualizar posiciones",
                    "Cada cuánto se refresca la ubicación de los couriers.",
                    sync_control,
                    t,
                ));
        }
    }
    let has_location = s.user_location.is_some();
    let location_action = interactive(
        row()
            .key("user-location-change")
            .role("button")
            .label("Cambiar ubicación")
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
            .press(t.press)
            .on_press(|state: &mut State| location::open_modal(state))
            .child(
                text(if has_location { "Cambiar" } else { "Definir" })
                    .font(theme::TAB_LABEL)
                    .color(t.text),
            ),
    );
    let location_label = text(location::user_label(s))
        .key("user-location-label")
        .font(theme::CAPTION)
        .color(t.text_secondary)
        .truncate();

    card("settings-map-card", t)
        .child(body)
        .child(hairline("settings-map-divider", t))
        .child(setting_row_el(
            "settings-user-location",
            "Tu ubicación",
            location_label,
            location_action,
            t,
        ))
}

fn theme_card(s: &State, t: &Tokens, _window_w: f32) -> El {
    let default_theme = s.theme_style == ThemeStyle::Mono
        && s.appearance == Appearance::System
        && s.accent == AccentStyle::Terracota
        && !s.reduce_motion;
    let reset = pill(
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
            state.set_theme_style(ThemeStyle::Mono);
            state.set_appearance(Appearance::System);
            state.set_accent(AccentStyle::Terracota);
            state.reduce_motion = false;
            toasts::push(
                state,
                tx,
                "Tema restablecido",
                toasts::ToastKind::Info,
            );
        },
    );

    let appearance = segmented_track(
        "appearance-pills",
        "Apariencia",
        vec![
            segment_button(
                "appearance-system",
                "Sistema",
                "Apariencia Sistema",
                None,
                Some(&MONITOR_ICON),
                s.appearance == Appearance::System,
                t,
                |state: &mut State| state.set_appearance(Appearance::System),
            ),
            segment_button(
                "appearance-light",
                "Claro",
                "Apariencia Claro",
                None,
                Some(&SUN_ICON),
                s.appearance == Appearance::Light,
                t,
                |state: &mut State| state.set_appearance(Appearance::Light),
            ),
            segment_button(
                "appearance-dark",
                "Oscuro",
                "Apariencia Oscuro",
                None,
                Some(&MOON_ICON),
                s.appearance == Appearance::Dark,
                t,
                |state: &mut State| state.set_appearance(Appearance::Dark),
            ),
        ],
        t,
    )
    .w(300.0);

    let motion = segmented_track(
        "settings-motion-pills",
        "Movimiento",
        vec![
            segment_button(
                "settings-motion-system",
                "Sistema",
                "Movimiento Sistema",
                Some("Sigue la preferencia de movimiento del sistema"),
                None,
                !s.reduce_motion,
                t,
                |state: &mut State| state.reduce_motion = false,
            ),
            segment_button(
                "settings-motion-reduced",
                "Reducido",
                "Movimiento Reducido",
                Some("Mantiene las animaciones en reposo"),
                None,
                s.reduce_motion,
                t,
                |state: &mut State| state.reduce_motion = true,
            ),
        ],
        t,
    )
    .w(220.0);

    // Theme and accent are compact dropdown buttons; option lists open as
    // anchored menus (mounted at the window root by view.rs) with stable
    // `theme-*` / `accent-*` option keys.
    let theme_dropdown = theme_dropdown_button(s, t);
    let accent_dropdown = accent_dropdown_button(s, t);
    let style_controls = col()
        .w_full()
        .min_w(0.0)
        .gap(0.0)
        .child(setting_row(
            "settings-theme-row",
            "Tema",
            "Elige el estilo de color de la interfaz.",
            theme_dropdown,
            t,
        ))
        .child(hairline("settings-theme-divider-accent", t))
        .child(setting_row(
            "settings-accent-row",
            "Color de acento",
            "Acento de botones, selección e indicadores.",
            accent_dropdown,
            t,
        ));

    let font_button = interactive(
        row()
            .key("settings-font-open")
            .role("button")
            .label("Cambiar fuente")
            .help("Elegir fuente de la interfaz")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w(240.0)
            .h(32.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .justify_end()
            .radius(8.0)
            .fill(t.panel)
            .border(1.0, t.control_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .press_fill(t.control_strong)
            .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                state.font_picker_open = true;
                state.font_query.replace_text("");
            })
            .child(
                text(s.font_family.clone())
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .max_w(200.0)
                    .truncate()
                    .help_when_truncated(s.font_family.clone()),
            )
            .child(icon(&CHEVRON_DOWN_ICON, 13.0).color(t.text_secondary)),
    );
    let font_desc = match font_variants_text(&s.font_family) {
        Some(variants) => format!(
            "Tipografía de la interfaz · {variants}. Se aplica al instante."
        ),
        None => "Tipografía de la interfaz; se aplica al instante.".to_string(),
    };

    let mut card_el = card("settings-theme-card", t)
        .child(setting_row(
            "settings-appearance-row",
            "Apariencia",
            "Claro, oscuro o según tu sistema.",
            appearance,
            t,
        ))
        .child(hairline("settings-theme-divider-1", t))
        .child(setting_row(
            "settings-motion-row",
            "Movimiento",
            "Reduce las animaciones de la interfaz.",
            motion,
            t,
        ))
        .child(hairline("settings-theme-divider-2", t))
        .child(setting_row(
            "settings-font-row",
            "Fuente",
            font_desc,
            font_button,
            t,
        ))
        .child(hairline("settings-theme-divider-3", t))
        .child(setting_block(
            "theme-style-row",
            "Estilo",
            "Paleta de colores de la aplicación.",
            col()
                .w_full()
                .gap(8.0)
                .child(style_controls)
                .child(theme_preview(s, t)),
            t,
        ));
    if !default_theme {
        card_el = card_el
            .child(hairline("settings-theme-divider-reset", t))
            .child(setting_row(
                "settings-reset-theme-row",
                "Restablecer tema",
                "Vuelve a Carbón, Terracota, Sistema y movimiento normal.",
                reset,
                t,
            ));
    }
    card_el
}

fn font_variants_text(name: &str) -> Option<String> {
    let option = crate::fonts::available_fonts()
        .iter()
        .find(|font| font.name.eq_ignore_ascii_case(name))?;
    Some(
        option
            .weights
            .iter()
            .map(|&weight| crate::fonts::weight_label(weight))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn update_card(s: &State, t: &Tokens) -> El {
    if crate::updater::is_managed_install() {
        return card("settings-update-card", t).child(setting_row(
            "settings-update-current",
            "Versión actual",
            "Tu organización administra las actualizaciones con Windows Installer.",
            setting_value(format!("v{}", crate::updater::current_version()), t),
            t,
        ));
    }
    let ready = s.updater.status == crate::updater::UpdaterStatus::Ready
        && (s.updater.prepared.is_some() || crate::host_mode::is_shell_hosted());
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
    let status_desc = text(status)
        .font(theme::CAPTION)
        .color(if s.updater.status == crate::updater::UpdaterStatus::Error {
            t.danger
        } else {
            t.text_secondary
        })
        .wrap();
    let mut card = card("settings-update-card", t)
        .child(setting_row(
            "settings-update-current",
            "Versión actual",
            "Versión instalada de LUMON Desktop.",
            setting_value(format!("v{}", crate::updater::current_version()), t),
            t,
        ))
        .child(hairline("settings-update-divider-1", t))
        .child(setting_row_el(
            "settings-update-status-row",
            "Estado",
            status_desc,
            action,
            t,
        ));
    if s.updater.status == crate::updater::UpdaterStatus::Downloading {
        let fraction = s.updater.progress_fraction().clamp(0.01, 0.99);
        card = card.child(
            row()
                .key("settings-update-progress")
                .w_full()
                .h(6.0)
                .my(8.0)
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
                .wrap()
                .py(6.0),
        );
    }
    card.child(hairline("settings-update-divider-2", t))
        .child(setting_row(
            "settings-auto-update-row",
            "Actualizaciones automáticas",
            "Al iniciar y cada 6 horas; solo versiones firmadas.",
            crate::merchant_ui::toggle_switch(
                "settings-auto-update",
                "Actualizaciones automáticas",
                s.updater.auto_check,
                false,
                t,
                |state: &mut State| state.updater.auto_check = !state.updater.auto_check,
            ),
            t,
        ))
}

fn security_card(s: &State, t: &Tokens) -> El {
    let passkeys_ready = s.cloud.enabled && s.cloud.providers.passkey;
    let detail = if passkeys_ready {
        "Gestiona tus passkeys en el navegador."
    } else if s.cloud.enabled {
        "Passkeys no está disponible en este servidor."
    } else {
        "Inicia sesión con el servidor para gestionar passkeys."
    };
    let action = if passkeys_ready {
        pill(
            "settings-passkeys",
            "Abrir",
            "Passkeys y seguridad",
            Some(&SHIELD_ICON),
            t.text,
            false,
            true,
            None,
            t,
            |state: &mut State, tx: &mut rune::Tx| {
                if let Err(err) = tx.open_url(&crate::cloud::passkey_setup_url()) {
                    toasts::push(
                        state,
                        tx,
                        format!("No se pudo abrir el navegador: {err}"),
                        toasts::ToastKind::Error,
                    );
                }
            },
        )
    } else {
        pill(
            "settings-passkeys",
            "No disponible",
            "Passkeys y seguridad",
            Some(&SHIELD_ICON),
            t.text_secondary,
            false,
            false,
            Some("Passkeys no disponibles"),
            t,
            |_state: &mut State, _tx: &mut rune::Tx| {},
        )
    };
    card("settings-security-card", t).child(setting_row(
        "settings-security-passkeys-row",
        "Passkeys y seguridad",
        detail,
        action,
        t,
    ))
}

/// Miniature "Rune Lab" previews of each experimental layer, rendered with the
/// real shaders/blur so the toggles show what they change.
fn experimental_gallery(s: &State, t: &Tokens) -> El {
    let mut row_el = row()
        .key("settings-exp-gallery")
        .w_full()
        .gap(8.0)
        .pb(12.0);
    let tiles: [(&'static str, &'static str, &'static str, bool, u8); 4] = [
        (
            "settings-exp-preview-aurora",
            "Aurora",
            "Campo de luz",
            s.experimental_aurora,
            0,
        ),
        (
            "settings-exp-preview-glass",
            "Cristal",
            "Desenfoque real",
            s.experimental_glass,
            1,
        ),
        (
            "settings-exp-preview-metal",
            "Cálido",
            "Marca plana",
            s.experimental_metal,
            2,
        ),
        (
            "settings-exp-preview-wow",
            "Wow",
            "Sombra cálida",
            s.experimental_wow,
            3,
        ),
    ];
    for (key, title, subtitle, active, kind) in tiles {
        let background = match kind {
            0 => {
                if active {
                    rune_fx::aurora(
                        AuroraSpec::new([t.canvas, t.hero_from, t.accent, t.panel_alt], 0.96, false)
                            .speed(0.0)
                            .seed(1.2),
                    )
                    .inert()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                } else {
                    el().inert()
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .linear_gradient(1.6, [(0.0, t.canvas), (1.0, t.panel_alt)])
                }
            }
            1 => {
                el()
                    .inert()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .linear_gradient(
                        2.1,
                        [
                            (0.0, t.hero_from),
                            (0.48, t.accent.alpha(0.65)),
                            (1.0, t.canvas),
                        ],
                    )
                    .child(
                        el().inert()
                            .absolute(18.0, 12.0)
                            .size(34.0, 34.0)
                            .radius(17.0)
                            .fill(t.accent_text.alpha(0.45)),
                    )
                    .child(
                        el().inert()
                            .absolute(66.0, 24.0)
                            .size(26.0, 26.0)
                            .radius(13.0)
                            .fill(t.accent.alpha(0.55)),
                    )
                    .child(
                        row()
                            .inert()
                            .absolute(14.0, 26.0)
                            .w(88.0)
                            .h(34.0)
                            .radius(11.0)
                            .center_y()
                            .justify_center()
                            .gap(5.0)
                            .fill(if active {
                                t.panel.alpha(0.70)
                            } else {
                                t.panel.alpha(0.94)
                            })
                            .border(1.0, t.control_border.alpha(0.75))
                            .border_layout()
                            .child(el().size(5.0, 5.0).radius(2.5).fill(t.accent_indicator))
                            .child(
                                text("Cristal Rune")
                                    .font(theme::CHIP_SUB)
                                    .color(t.text),
                            ),
                    )
            }
            2 => {
                let mark = if active {
                    crate::rune_fx::brand_orb(38.0, t, s.theme_style, false)
                } else {
                    el().size(38.0, 38.0)
                        .radius(19.0)
                        .fill(t.control_strong)
                        .child(icon(&LAYERS_ICON, 18.0).color(t.text_secondary))
                };
                el()
                    .inert()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .linear_gradient(
                        2.3,
                        [(0.0, t.panel_alt), (0.6, t.hero_from), (1.0, t.canvas)],
                    )
                    .child(
                        el().inert()
                            .absolute(0.0, 0.0)
                            .w_full()
                            .h_full()
                            .center()
                            .pb(20.0)
                            .child(mark),
                    )
            }
            _ => {
                let lettering = text("LUMON")
                    .font(TextStyle::new(24.0, 800.0).lh(28.0).tracking(-0.4))
                    .color(if active { t.text } else { t.text_secondary });
                let lettering = if active {
                    rune_fx::holo_text(lettering, t, false, 0.85)
                } else {
                    lettering
                };
                el()
                    .inert()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .linear_gradient(
                        2.0,
                        [
                            (0.0, t.hero_from),
                            (0.55, t.panel),
                            (1.0, t.canvas),
                        ],
                    )
                    .child(
                        el().inert()
                            .absolute(0.0, 0.0)
                            .w_full()
                            .h(78.0)
                            .center()
                            .child(lettering),
                    )
            }
        };
        let overlay = col()
            .inert()
            .w_full()
            .h_full()
            .justify_end()
            .padding(9.0)
            .gap(1.0)
            .linear_gradient(
                1.57,
                [
                    (0.0, t.panel.alpha(0.0)),
                    (0.45, t.panel.alpha(0.0)),
                    (1.0, t.panel.alpha(0.88)),
                ],
            )
            .child(
                row()
                    .center_y()
                    .gap(5.0)
                    .child(
                        el().size(5.0, 5.0)
                            .radius(2.5)
                            .fill(if active {
                                t.accent_indicator
                            } else {
                                t.text_secondary.alpha(0.6)
                            }),
                    )
                    .child(text(title).font(theme::CHIP_TITLE).color(t.text)),
            )
            .child(
                text(subtitle)
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary)
                    .truncate(),
            );
        let status = row()
            .inert()
            .pin(Some(7.0), Some(7.0), None, None)
            .h(18.0)
            .px(6.0)
            .radius(9.0)
            .center_y()
            .gap(4.0)
            .fill(t.panel.alpha(0.88))
            .border(1.0, t.panel_border)
            .border_layout()
            .child(
                el().size(4.0, 4.0)
                    .radius(2.0)
                    .fill(if active { t.success } else { t.text_secondary }),
            )
            .child(
                text(if active { "Activa" } else { "Apagada" })
                    .font(theme::CHIP_SUB)
                    .color(if active { t.text } else { t.text_secondary }),
            );
        let tile = col()
            .key(key)
            .grow(1.0)
            .min_w(112.0)
            .h(110.0)
            .radius(16.0)
            .continuous_corners()
            .clip_rounded(16.0)
            .fill(t.canvas)
            .border(1.0, if active {
                t.accent_border.alpha(0.8)
            } else {
                t.panel_border
            })
            .border_layout()
            .shadow(2.0, 8.0, theme::shadow(t))
            .child(background)
            .child(overlay)
            .child(status);
        row_el = row_el.child(tile);
    }
    row_el
}

fn experimental_card(s: &State, t: &Tokens) -> El {
    let toggle = |key, label: &'static str, checked: bool, on_press: fn(&mut State)| {
        crate::merchant_ui::toggle_switch(key, label, checked, false, t, on_press)
    };
    let defaults = s.experimental_aurora
        && s.experimental_glass
        && s.experimental_metal
        && s.experimental_wow;
    let reset = pill(
        "settings-exp-reset",
        "Restablecer",
        "Restablecer exploraciones visuales",
        Some(&REPEAT_ICON),
        t.text_secondary,
        false,
        !defaults,
        Some("Las exploraciones ya están por defecto"),
        t,
        |state: &mut State, tx: &mut rune::Tx| {
            state.experimental_aurora = true;
            state.experimental_glass = true;
            state.experimental_metal = true;
            state.experimental_wow = true;
            toasts::push(
                state,
                tx,
                "Exploraciones restablecidas",
                toasts::ToastKind::Info,
            );
        },
    );
    card("settings-experimental-card", t)
        .child(experimental_gallery(s, t))
        .child(hairline("settings-exp-gallery-divider", t))
        .child(setting_row(
            "settings-exp-aurora-row",
            "Campo aurora Rune",
            "Auroras del tema en portada, inicio, hero y vista previa.",
            toggle(
                "settings-exp-aurora",
                "Campo aurora Rune",
                s.experimental_aurora,
                |state: &mut State| state.experimental_aurora = !state.experimental_aurora,
            ),
            t,
        ))
        .child(hairline("settings-exp-divider-1", t))
        .child(setting_row(
            "settings-exp-glass-row",
            "Cristal y desenfoque",
            "Vidrio esmerilado en portada, vista previa y superposiciones.",
            toggle(
                "settings-exp-glass",
                "Cristal y desenfoque",
                s.experimental_glass,
                |state: &mut State| state.experimental_glass = !state.experimental_glass,
            ),
            t,
        ))
        .child(hairline("settings-exp-divider-2", t))
        .child(setting_row(
            "settings-exp-metal-row",
            "Cristal cálido",
            "Superficies mate y marca plana con luz cálida, sin reflejos metálicos.",
            toggle(
                "settings-exp-metal",
                "Cristal cálido",
                s.experimental_metal,
                |state: &mut State| state.experimental_metal = !state.experimental_metal,
            ),
            t,
        ))
        .child(hairline("settings-exp-divider-3", t))
        .child(setting_row(
            "settings-exp-wow-row",
            "Contraste editorial",
            "Más profundidad y movimiento en auroras y acentos Rune.",
            toggle(
                "settings-exp-wow",
                "Contraste editorial",
                s.experimental_wow,
                |state: &mut State| state.experimental_wow = !state.experimental_wow,
            ),
            t,
        ))
        .child(hairline("settings-exp-divider-4", t))
        .child(setting_row(
            "settings-exp-reset-row",
            "Valores de exploración",
            "Vuelve a aurora, cristal cálido y contraste editorial activos.",
            reset,
            t,
        ))
}

fn developer_card(
    s: &State,
    adapter: Option<&rune::AdapterInfo>,
    t: &Tokens,
) -> El {
    let layers = {
        let mut items: Vec<&str> = Vec::new();
        if s.experimental_aurora {
            items.push("Aurora");
        }
        if s.experimental_glass {
            items.push("Cristal");
        }
        if s.experimental_metal {
            items.push("Cálido");
        }
        if s.experimental_wow {
            items.push("Contraste");
        }
        if items.is_empty() {
            "Clásico".to_string()
        } else {
            items.join(" · ")
        }
    };
    let swatch = |name: &'static str, swatch_color: Color| {
        row()
            .h(28.0)
            .px(7.0)
            .gap(6.0)
            .radius(9.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .child(
                el().size(14.0, 14.0)
                    .radius(4.0)
                    .fill(swatch_color)
                    .border(1.0, t.control_border)
                    .border_layout(),
            )
            .child(
                text(name)
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            )
    };
    let tokens = col()
        .key("settings-dev-tokens")
        .w_full()
        .py(12.0)
        .gap(8.0)
        .child(text("Tokens del tema").font(theme::CARD_TITLE).color(t.text))
        .child(
            text("Muestras en vivo de la paleta resuelta.")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .child(swatch("Lienzo", t.canvas))
                .child(swatch("Panel", t.panel))
                .child(swatch("Acento", t.accent))
                .child(swatch("Texto", t.text))
                .child(swatch("Éxito", t.success))
                .child(swatch("Alerta", t.warning))
                .child(swatch("Peligro", t.danger)),
        );
    card("settings-developer-card", t)
        .child(setting_row(
            "settings-dev-hud-row",
            "HUD de desarrollo",
            "Superposición flotante con tema, motor, capas Rune y p95 de cuadro.",
            crate::merchant_ui::toggle_switch(
                "settings-dev-hud",
                "HUD de desarrollo",
                s.developer_hud,
                false,
                t,
                |state: &mut State| state.developer_hud = !state.developer_hud,
            ),
            t,
        ))
        .child(hairline("settings-dev-divider-1", t))
        .child(setting_row(
            "settings-dev-version-row",
            "Versión",
            "Versión de LUMON Desktop en ejecución.",
            setting_value(format!("v{}", crate::updater::current_version()), t),
            t,
        ))
        .child(hairline("settings-dev-divider-2", t))
        .child(setting_row(
            "settings-dev-engine-row",
            "Motor gráfico",
            "Renderizado activo para esta sesión.",
            setting_value(renderer_status_label(adapter), t),
            t,
        ))
        .child(hairline("settings-dev-divider-3", t))
        .child(setting_row(
            "settings-dev-theme-row",
            "Tema y apariencia",
            "Paleta y modo resueltos actualmente.",
            setting_value(
                format!("{} · {}", s.theme_style.label(), s.appearance.label()),
                t,
            ),
            t,
        ))
        .child(hairline("settings-dev-divider-4", t))
        .child(setting_row(
            "settings-dev-layers-row",
            "Capas Rune",
            "Exploraciones visuales activas.",
            setting_value(layers, t),
            t,
        ))
        .child(hairline("settings-dev-divider-5", t))
        .child(setting_row(
            "settings-dev-pacing-row",
            "Ritmo de cuadros",
            "Ambiente a 60 fps; scroll, navegación e interacción a la frecuencia de la pantalla (120 Hz en pantallas de 120 Hz); 15 Hz sin foco.",
            setting_value("60 fps · 120 Hz · 15 Hz".to_string(), t),
            t,
        ))
        .child(hairline("settings-dev-divider-6", t))
        .child(tokens)
}

fn protection_card(s: &State, t: &Tokens) -> El {
    if s.role == crate::Role::CourierAdmin
        && let Some(card) = crate::agency_ops::security_card(s, t)
    {
        return col()
            .key("settings-protection-card")
            .w_full()
            .gap(8.0)
            .child(card);
    }
    let env_configured =
        matches!(crate::fleet_node::FleetConfig::from_env(), Ok(Some(_)));
    let (detail, status, action) = if env_configured {
        (
            "El cifrado se configura en el servidor con FLEET_DB_KEY o FLEET_DB_KEY_FILE. No se puede activar desde la app.",
            "Configurado en el servidor".to_string(),
            None,
        )
    } else if s.role == crate::Role::CourierAdmin {
        (
            "Activa el servicio de tu agencia en Administración para cifrar la base de datos del Fleet Node en este equipo con SQLCipher y guardar la llave en Windows Credential Manager.",
            "No activado".to_string(),
            Some(pill(
                "settings-protection-open",
                "Abrir",
                "Abrir Administración",
                Some(&LOCK_ICON),
                t.text,
                false,
                true,
                None,
                t,
                |state: &mut State, _tx: &mut rune::Tx| {
                    state.selected = 6;
                },
            )),
        )
    } else {
        (
            "Disponible en el perfil Courier admin. Cifra la base de datos del Fleet Node con SQLCipher y guarda la llave en Windows Credential Manager.",
            "Solo Courier admin".to_string(),
            None,
        )
    };
    let control = action.unwrap_or_else(|| setting_value(status, t));
    card("settings-protection-card", t).child(setting_row_el(
        "settings-protection-row",
        "Protección de datos de la flota",
        setting_desc(detail, t),
        control,
        t,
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
        .child(setting_row(
            "settings-profile-row",
            "Cuenta",
            identity,
            action,
            t,
        ))
        .child(hairline("settings-profile-divider", t))
        .child(setting_row(
            "settings-onboarding-row",
            "Introducción",
            "Vuelve a ver el recorrido inicial de LUMON.",
            pill(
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
            ),
            t,
        ))
}

fn session_card(s: &State, t: &Tokens) -> El {
    let filters_dirty = !s.search.text.trim().is_empty()
        || crate::explore::has_product_filters(s)
        || s.sort != 0
        || !s.explore_biz_query.text.trim().is_empty()
        || !s.storefront_query.text.trim().is_empty() || s.storefront_category != 0;
    let cart_dirty = !s.cart.is_empty();
    let prefs_dirty = s.theme_style != ThemeStyle::Mono
        || s.appearance != Appearance::System
        || s.reduce_motion
        || s.renderer_mode != crate::persistence::RendererMode::Auto
        || s.font_family != crate::fonts::DEFAULT_FONT_FAMILY
        || s.map_layer != MapLayer::Minimal
        || s.map_detail != MapDetail::Neighborhood
        || !s.map_auto_fit
        || s.map_sync_secs != 8
        || !s.updater.auto_check
        || s.user_location.is_some()
        || s.sort != 0
        || !s.favorites.is_empty()
        || !s.favorite_ids.is_empty()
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
        || !s.favorite_ids.is_empty()
        || !s.orders.is_empty()
        || !s.recent.is_empty()
        || !s.recent_searches.is_empty()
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
        .child(setting_row(
            "settings-session-filters",
            "Restablecer filtros",
            "Limpia búsqueda, categoría, orden y filtros activos.",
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
                    crate::explore::clear_filters(state);
                    state.business_view = None;
                    state.storefront_query.replace_text("");
                    state.storefront_category = 0;
                    state.storefront_limit = crate::explore::PAGE_SIZE;
                    toasts::push(state, tx, "Filtros restablecidos", toasts::ToastKind::Info);
                },
            ),
            t,
        ))
        .child(hairline("settings-session-divider-1", t))
        .child(setting_row(
            "settings-session-cart",
            "Limpiar carrito",
            "Quita los productos del carrito actual.",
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
        .child(setting_row(
            "settings-session-prefs",
            "Restablecer preferencias",
            "Vuelve a los valores por defecto y borra datos locales de negocio y agencia.",
            pill(
                "settings-reset-prefs",
                "Restablecer",
                "Restablecer preferencias",
                None,
                t.danger,
                true,
                prefs_dirty,
                Some("Las preferencias ya están por defecto"),
                t,
                |state: &mut State, tx: &mut rune::Tx| {
                    state.disclosure.confirmation = Some(Reset::Preferences);
                    tx.focus_when_shown("settings-reset-cancel", true);
                },
            ),
            t,
        ))
        .child(hairline("settings-session-divider-2", t))
        .child(setting_row(
            "settings-session-data",
            "Borrar datos de sesión",
            "Elimina carrito, pedidos, favoritos, avisos, historial y chat.",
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
                    state.disclosure.confirmation = Some(Reset::Session);
                    tx.focus_when_shown("settings-reset-cancel", true);
                },
            ),
            t,
        ))
}

fn keycap(label: &'static str, t: &Tokens) -> El {
    crate::rune_fx::plastic(
        row()
            .key(format!("keycap-{label}"))
            .h(24.0)
            .min_w(24.0)
            .px(7.0)
            .radius(7.0)
            .center()
            .continuous_corners()
            .linear_gradient(1.57, [(0.0, t.panel_alt), (0.55, t.control), (1.0, t.control_strong)])
            .border_sides([1.0, 1.0, 2.0, 1.0], t.panel_border)
            .border_layout()
            .shadow(2.0, 5.0, theme::shadow(t))
            .child(text(label).font(theme::CHIP_SUB).color(t.text)),
    )
}

fn shortcut_row(
    key: &'static str,
    label: &'static str,
    description: &'static str,
    keys: &[&'static str],
    t: &Tokens,
) -> El {
    let mut keycaps = row().key("shortcut-keys").center_y().gap(4.0);
    for key in keys {
        keycaps = keycaps.child(keycap(key, t));
    }
    setting_row(key, label, description, keycaps, t)
}

fn shortcuts_card(t: &Tokens) -> El {
    card("settings-shortcuts-card", t)
        .child(shortcut_row(
            "shortcut-search",
            "Buscar y comandos",
            "Abre la paleta de comandos.",
            &["Ctrl", "K"],
            t,
        ))
        .child(hairline("settings-shortcuts-divider-1", t))
        .child(shortcut_row(
            "shortcut-close",
            "Cerrar ventanas",
            "Cierra diálogos y paneles abiertos.",
            &["Esc"],
            t,
        ))
        .child(hairline("settings-shortcuts-divider-2", t))
        .child(shortcut_row(
            "shortcut-nav",
            "Navegar",
            "Recorre los controles de la pantalla.",
            &["Tab"],
            t,
        ))
        .child(hairline("settings-shortcuts-divider-3", t))
        .child(shortcut_row(
            "shortcut-enter",
            "Activar",
            "Confirma el control enfocado.",
            &["Enter"],
            t,
        ))
}

fn meta_row(
    key: &'static str,
    label: &'static str,
    description: &'static str,
    value: String,
    t: &Tokens,
) -> El {
    setting_row(key, label, description, setting_value(value, t), t)
}

/// Human-readable current renderer from Rune's live adapter identity:
/// `None` means `CpuPainter`; a `DeviceType::Cpu` adapter is a software GPU.
pub(crate) fn renderer_status_label(adapter: Option<&rune::AdapterInfo>) -> String {
    match adapter {
        None => "CPU (sin GPU)".to_string(),
        Some(info) => {
            let name = info.name.trim();
            let name = if name.is_empty() {
                "Adaptador gr\u{00e1}fico"
            } else {
                name
            };
            if info.device_type == rune::DeviceType::Cpu {
                format!("GPU software \u{00b7} {name}")
            } else {
                format!("GPU \u{00b7} {name}")
            }
        }
    }
}

fn renderer_card(s: &State, adapter: Option<&rune::AdapterInfo>, t: &Tokens) -> El {
    use crate::persistence::RendererMode;
    let runtime = renderer_status_label(adapter);
    let mode = segmented_track(
        "settings-renderer-pills",
        "Renderizado",
        vec![
            segment_button(
                "settings-render-auto",
                "Autom\u{00e1}tico",
                "Renderizado autom\u{00e1}tico",
                Some("Usa la GPU si est\u{00e1} disponible; si no, la CPU"),
                None,
                s.renderer_mode == RendererMode::Auto,
                t,
                |state: &mut State| state.renderer_mode = RendererMode::Auto,
            ),
            segment_button(
                "settings-render-cpu",
                "Solo CPU",
                "Renderizado solo CPU",
                Some("Fuerza el renderizado por CPU; se aplica al reiniciar"),
                None,
                s.renderer_mode == RendererMode::CpuOnly,
                t,
                |state: &mut State| state.renderer_mode = RendererMode::CpuOnly,
            ),
        ],
        t,
    )
    .w(240.0);

    let diagnostics = &s.diagnostics;
    let busy = diagnostics.busy();
    let mut panel = card("settings-renderer-card", t)
        .child(setting_row(
            "settings-renderer-row",
            "Motor gr\u{00e1}fico",
            "Automático usa la GPU disponible o recurre a la CPU. El cambio se aplica al reiniciar LUMON.",
            mode,
            t,
        ))
        .child(hairline("settings-renderer-divider", t))
        .child(setting_row(
            "settings-renderer-status",
            "Renderizado actual",
            "Motor en uso en esta sesi\u{00f3}n.",
            setting_value(runtime, t),
            t,
        ))
        .child(hairline("settings-usage-divider", t))
        .child(setting_row(
            "settings-usage",
            "Uso de recursos",
            "Medición puntual de esta ventana y del proceso de LUMON. Los datos se quedan en el equipo.",
            pill(
                "settings-usage-measure",
                if busy { "Midiendo…" } else { "Medir uso" },
                "Medir uso de recursos de LUMON",
                Some(&REPEAT_ICON),
                t.text,
                false,
                !busy,
                busy.then_some("Midiendo el uso de recursos"),
                t,
                |state, _| state.diagnostics.measure(),
            ),
            t,
        ));
    if let Some(usage) = &diagnostics.usage {
        let (frame, description) = diagnostics.frame.map_or_else(
            || (None, "No se registraron cuadros en esta ventana.".to_string()),
            |(ms, count)| (
                Some(format!("{ms:.2} ms")),
                format!("Tiempo de actualización y preparación del 95 % de los últimos {count} cuadros dibujados."),
            ),
        );
        for (key, title, hint, value) in [
            ("settings-usage-cpu", "CPU", "Porcentaje de la capacidad disponible.", usage.cpu.map(|v| format!("{v:.1} %"))),
            ("settings-usage-ram", "Memoria", "Memoria física en uso por la app.", usage.working_set_mib.map(|v| format!("{v} MiB"))),
            ("settings-usage-gpu", "GPU", "Motor gráfico con mayor uso por la app.", usage.gpu.map(|v| format!("{v} %"))),
            ("settings-usage-frame", "Tiempo por cuadro · p95", description.as_str(), frame),
        ] {
            panel = panel.child(setting_row(
                key,
                title,
                hint,
                setting_value(value.unwrap_or_else(|| "No disponible".into()), t),
                t,
            ));
        }
    }
    panel
}

fn personalization_card(s: &State, t: &Tokens) -> El {
    let enabled = s.personalization.learning_enabled;
    let status = if enabled { "Activada" } else { "Desactivada" };
    card("settings-personalization-card", t)
        .child(setting_row(
            "settings-personalization-status",
            "Aprendizaje personalizado",
            "Usa tus favoritos, pedidos y búsquedas para mejorar recomendaciones. Es opcional y puedes borrar los datos cuando quieras.",
            setting_value(status.to_string(), t),
            t,
        ))
        .child(hairline("settings-personalization-divider-1", t))
        .child(setting_row(
            "settings-personalization-toggle-row",
            if enabled { "Desactivar aprendizaje" } else { "Activar aprendizaje" },
            if enabled {
                "Al desactivarlo se borran los eventos aprendidos de tu cuenta."
            } else {
                "Solo se aprende de tu cuenta si lo activas explícitamente."
            },
            pill(
                "settings-personalization-toggle",
                if enabled { "Desactivar" } else { "Activar" },
                "Cambiar consentimiento de personalización",
                None,
                t.text,
                false,
                true,
                None,
                t,
                |state, _| {
                    crate::cloud::set_personalization_learning(
                        state,
                        !state.personalization.learning_enabled,
                    );
                },
            ),
            t,
        ))
        .child(hairline("settings-personalization-divider-2", t))
        .child(setting_row(
            "settings-personalization-clear-row",
            "Borrar datos aprendidos",
            "Elimina los eventos de aprendizaje de esta cuenta y desactiva el aprendizaje.",
            pill(
                "settings-personalization-clear",
                "Borrar datos",
                "Borrar datos de personalización",
                Some(&TRASH_ICON),
                t.text,
                false,
                true,
                None,
                t,
                |state, _| crate::cloud::clear_personalization_data(state),
            ),
            t,
        ))
}

fn data_card(s: &State, t: &Tokens) -> El {
    let mut data = card("settings-data-card", t);
    if s.role == crate::Role::Cliente {
        data = data
            .child(meta_row(
                "settings-data-catalog",
                "Cat\u{00e1}logo",
                "Productos, categor\u{00ed}as y negocios del cat\u{00e1}logo local.",
                format!(
                    "{} productos \u{00b7} {} categor\u{00ed}as \u{00b7} {} negocios",
                    catalog::products().len(),
                    home::product_categories().len(),
                    catalog::businesses().len()
                ),
                t,
            ))
            .child(hairline("settings-data-divider-catalog", t));
    }
    data.child(meta_row(
        "settings-data-map",
        "Mapa",
        "Atribuci\u{00f3}n de la capa de mapa actual.",
        s.map_layer.attribution().to_string(),
        t,
    ))
    .child(hairline("settings-data-divider-map", t))
    .child(meta_row(
        "settings-data-version",
        "Versi\u{00f3}n",
        "Versi\u{00f3}n instalada y motor de interfaz.",
        format!("v{} \u{00b7} Rune", crate::updater::current_version()),
        t,
    ))
    .child(hairline("settings-data-divider-version", t))
    .child(meta_row(
        "settings-data-license",
        "Licencia",
        "C\u{00f3}digo abierto con avisos de terceros.",
        "MIT + NOTICE \u{00b7} c\u{00f3}digo disponible".to_string(),
        t,
    ))
    .child(hairline("settings-data-divider-license", t))
    .child(
        text("Gracias a Rune, Anomaly, Inter, Lucide, OpenStreetMap, Esri y al ecosistema Rust. Cr\u{00e9}ditos completos en ACKNOWLEDGEMENTS.md y THIRD_PARTY_NOTICES.md.")
            .key("settings-data-credits")
            .font(theme::CAPTION)
            .color(t.text_secondary)
            .wrap()
            .py(8.0),
    )
}
