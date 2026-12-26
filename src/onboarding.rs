//! First-run welcome overlay — a short tour of the desktop app and a quick
//! theme / appearance choice. Mounted by the shell while `State::onboarding`
//! is set; it dismisses on outside click, Escape, "Ahora no" or
//! "Explorar el catálogo". The personalization pills mirror Ajustes, so the
//! pick applies immediately without leaving the dialog.

use rune::{El, Icon, LoopSpec, col, el, icon, row, text};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::{BEACON, COMMAND_ICON, STORE_ICON, TRUCK_ICON};
use crate::theme::{self, Appearance, ThemeStyle, Tokens};
use crate::view::interactive;

/// Centered welcome dialog over the modal scrim.
pub fn overlay(s: &State, t: &Tokens) -> El {
    // Counts come from the bundled catalog snapshot, never hardcoded.
    let categories = home::product_categories().len();
    let products = catalog::products().len();
    let businesses = catalog::businesses().len();
    let _ = (categories, products, businesses);
    let marketplace = "Catálogo real de Limón.".to_string();

    let shortcut_keys = row()
        .key("onb-shortcut-keys")
        .center_y()
        .gap(4.0)
        .inert()
        .child(shortcut_keycap("Ctrl", t))
        .child(shortcut_keycap("K", t));

    let features = col()
        .key("onboarding-features")
        .w_full()
        .gap(10.0)
        .child(feature_row(
            "onb-feature-local",
            &STORE_ICON,
            "Cerca de ti",
            marketplace,
            None,
            t,
        ))
        .child(feature_row(
            "onb-feature-orders",
            &TRUCK_ICON,
            "Pedidos de esta sesión",
            "Carrito, entrega, pago y seguimiento."
                .to_string(),
            None,
            t,
        ))
        .child(feature_row(
            "onb-feature-keyboard",
            &COMMAND_ICON,
            "Hecho para teclado",
            "Busca productos, negocios y acciones.".to_string(),
            Some(shortcut_keys),
            t,
        ));

    let mut theme_pills = row()
        .key("onb-theme-pills")
        .center_y()
        .flex_wrap()
        .gap(6.0)
        .child(option_pill(
            "onb-mono",
            "Mono",
            s.theme_style == ThemeStyle::Mono,
            t,
            |state: &mut State| state.set_theme_style(ThemeStyle::Mono),
        ))
        .child(option_pill(
            "onb-color",
            "Ultramar",
            s.theme_style == ThemeStyle::Color,
            t,
            |state: &mut State| state.set_theme_style(ThemeStyle::Color),
        ));
    if s.onboarding_more_themes
        || matches!(
            s.theme_style,
            ThemeStyle::Emerald | ThemeStyle::Sunset | ThemeStyle::Violet
        )
    {
        theme_pills = theme_pills
            .child(option_pill(
                "onb-emerald",
                "Esmeralda",
                s.theme_style == ThemeStyle::Emerald,
                t,
                |state: &mut State| state.set_theme_style(ThemeStyle::Emerald),
            ))
            .child(option_pill(
                "onb-sunset",
                "Atardecer",
                s.theme_style == ThemeStyle::Sunset,
                t,
                |state: &mut State| state.set_theme_style(ThemeStyle::Sunset),
            ))
            .child(option_pill(
                "onb-violet",
                "Violeta",
                s.theme_style == ThemeStyle::Violet,
                t,
                |state: &mut State| state.set_theme_style(ThemeStyle::Violet),
            ));
    }
    theme_pills = theme_pills.child(interactive(
        row()
            .key("onb-more-themes")
            .role("button")
            .label(if s.onboarding_more_themes {
                "Ocultar temas"
            } else {
                "Más temas"
            })
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(12.0)
            .radius(16.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.onboarding_more_themes = !state.onboarding_more_themes;
            })
            .child(
                text(if s.onboarding_more_themes {
                    "Menos"
                } else {
                    "Más temas"
                })
                .font(theme::TAB_LABEL)
                .color(t.text_secondary),
            ),
    ));

    let prefs = col()
        .key("onboarding-prefs")
        .w_full()
        .gap(10.0)
        .child(
            row()
                .key("onb-theme-group")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Tema").font(theme::CAPTION).color(t.text_secondary))
                .child(theme_pills),
        )
        .child(
            row()
                .key("onb-appearance-group")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Apariencia")
                        .font(theme::CAPTION)
                        .color(t.text_secondary),
                )
                .child(
                    row()
                        .key("onb-appearance-pills")
                        .center_y()
                        .gap(6.0)
                        .child(option_pill(
                            "onb-system",
                            "Sistema",
                            s.appearance == Appearance::System,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::System),
                        ))
                        .child(option_pill(
                            "onb-light",
                            "Claro",
                            s.appearance == Appearance::Light,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::Light),
                        ))
                        .child(option_pill(
                            "onb-dark",
                            "Oscuro",
                            s.appearance == Appearance::Dark,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::Dark),
                        )),
                ),
        );

    let body = col()
        .key("onboarding-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(22.0)
        .py(14.0)
        .gap(14.0)
        .justify_center()
        .child(features)
        .child(prefs);

    let skip = interactive(
        row()
            .key("onboarding-skip")
            .role("button")
            .label("Ahora no")
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .h(44.0)
            .px(18.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.onboarding = false;
                state.landing = false;
            })
            .child(text("Ahora no").font(theme::BUTTON).color(t.text)),
    );

    let start = interactive(
        row()
            .key("onboarding-start")
            .role("button")
            .label("Explorar el catálogo")
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .default_button()
            .h(44.0)
            .px(20.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .fill(t.accent)
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| {
                state.onboarding = false;
                state.landing = false;
                state.go_to(1);
            })
            .child(
                text("Explorar el catálogo")
                    .font(theme::BUTTON)
                    .color(t.on_accent),
            ),
    );

    let footer = row()
        .key("onboarding-footer")
        .w_full()
        .px(22.0)
        .pt(6.0)
        .pb(18.0)
        .gap(8.0)
        .center_y()
        .justify_end()
        .child(skip)
        .child(start);

    let dialog = col()
        .key("onboarding-dialog")
        .role("dialog")
        .label("Bienvenida a Lumon Desktop")
        .w(660.0)
        .h(520.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| {
            state.onboarding = false;
            state.landing = false;
        })
        .child(hero_band(t))
        .child(body)
        .child(footer);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(dialog)
}

/// Layered header band: accent wash, radial glow, a slowly sweeping conic
/// sheen and a panel-tone veil behind the brand mark and welcome copy. Clipped
/// to the band's own rounded box (top corners match the dialog radius) so the
/// layers never spill into the body; the wash fades to the panel tone before
/// the bottom edge, and the veil keeps the copy legible while leaving the
/// ambience visible to the right. All ambient layers are inert.
fn hero_band(t: &Tokens) -> El {
    let wash = el()
        .key("onb-wash")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            2.35,
            [(0.0, t.accent.alpha(0.18)), (0.45, t.panel), (1.0, t.panel)],
        )
        .inert();

    let glow = el()
        .key("onb-glow")
        .absolute_frac(-0.04, -0.96)
        .size(340.0, 340.0)
        .radius(170.0)
        .radial_gradient(
            [0.42, 0.5],
            170.0,
            [
                (0.0, t.accent.alpha(0.34)),
                (0.55, t.accent.alpha(0.10)),
                (1.0, t.accent.alpha(0.0)),
            ],
        )
        .inert();

    let sheen = el()
        .key("onb-sheen")
        .absolute_frac(-0.10, -0.85)
        .size(260.0, 260.0)
        .radius(130.0)
        .conic_gradient(
            [0.5, 0.5],
            0.0,
            [
                (0.0, t.accent.alpha(0.0)),
                (0.22, t.accent.alpha(0.16)),
                (0.42, t.accent.alpha(0.0)),
                (0.75, t.accent.alpha(0.09)),
                (1.0, t.accent.alpha(0.0)),
            ],
        )
        .looping(LoopSpec::conic_angle(14.0))
        .inert();

    // Panel-tone veil under the copy: opaque across the left copy column,
    // fading out around 70% width so the ambience stays visible on the right.
    let veil = el()
        .key("onb-veil")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .linear_gradient(
            0.0,
            [
                (0.0, t.panel.alpha(0.92)),
                (0.45, t.panel.alpha(0.92)),
                (0.70, t.panel.alpha(0.0)),
                (1.0, t.panel.alpha(0.0)),
            ],
        )
        .inert();

    let content = col()
        .key("onb-hero-content")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(22.0)
        .gap(4.0)
        .justify_center()
        .child(
            row()
                .key("onb-brand")
                .center_y()
                .gap(8.0)
                .child(icon(&BEACON, 30.0).color(t.brand))
                .child(text("LUMON").font(theme::EYEBROW).color(t.accent_text)),
        )
        .child(
            text("Bienvenido a Lumon Desktop")
                .font(theme::PRODUCT_TITLE)
                .color(t.text),
        )
        .child(
            text("Tu barrio, tus negocios y tus pedidos en una app de escritorio nativa.")
                .font(theme::BODY)
                .color(t.text_secondary)
                .wrap(),
        );

    row()
        .key("onb-hero")
        .w_full()
        .h(120.0)
        .fill(t.panel)
        .corners([22.0, 22.0, 0.0, 0.0])
        .clip_rounded(22.0)
        .child(wash)
        .child(glow)
        .child(sheen)
        .child(veil)
        .child(content)
}

/// Keycap chip matching the Ajustes shortcut anatomy, for decorative shortcut
/// hints inside the onboarding feature row.
fn shortcut_keycap(label: &'static str, t: &Tokens) -> El {
    row()
        .key(format!("onb-keycap-{label}"))
        .h(22.0)
        .min_w(22.0)
        .px(7.0)
        .radius(7.0)
        .center()
        .fill(t.control_strong)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(text(label).font(theme::CHIP_SUB).color(t.text_secondary))
}

/// Feature card row: accent-tinted icon tile, title and a concrete one-line
/// description, with an optional trailing element (used for keycap hints).
/// Tonal control surface with a 1px hairline and radius 14.
fn feature_row(
    key: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    body: String,
    trailing: Option<El>,
    t: &Tokens,
) -> El {
    let mut card = row()
        .key(key)
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().size(34.0, 34.0)
                .radius(10.0)
                .fill(t.accent_soft)
                .center()
                .child(icon(glyph, 18.0).color(t.accent_text)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(title).font(theme::PANEL_TITLE).color(t.text))
                .child(text(body).font(theme::BODY).color(t.text_secondary).wrap()),
        );
    if let Some(trailing) = trailing {
        card = card.child(trailing);
    }
    card
}

/// Pill toggle shared by the Tema and Apariencia groups; selected uses the
/// accent fill with on-accent text, unselected sits on the control tone.
fn option_pill(
    key: &'static str,
    label: &'static str,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .checked(selected)
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .h(32.0)
            .px(14.0)
            .radius(16.0)
            .center_y()
            .fill(if selected { t.accent_soft } else { t.control })
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_soft
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_soft
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(if selected {
                t.accent_text
            } else {
                t.text
            })),
    )
}
