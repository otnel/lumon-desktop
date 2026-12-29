//! First-run welcome overlay — a short tour of the desktop app and a quick
//! theme / appearance choice. Mounted by the shell while `State::onboarding`
//! is set; it dismisses on outside click, Escape, "Ahora no" or
//! "Explorar el catálogo". The personalization pills mirror Ajustes, so the
//! pick applies immediately without leaving the dialog.

use rune::{
    El, Icon, LineCap, LoopSpec, Path, Shape, canvas, col, el, icon, row, text,
};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::{BEACON, COMMAND_ICON, STORE_ICON, TRUCK_ICON};
use crate::rune_fx::{self, AuroraSpec};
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
        .gap(8.0)
        .child(feature_row(
            "onb-feature-local",
            "01",
            &STORE_ICON,
            "Cerca de ti",
            marketplace,
            None,
            t,
        ))
        .child(feature_row(
            "onb-feature-orders",
            "02",
            &TRUCK_ICON,
            "Pedidos de esta sesión",
            "Carrito, entrega, pago y seguimiento."
                .to_string(),
            None,
            t,
        ))
        .child(feature_row(
            "onb-feature-keyboard",
            "03",
            &COMMAND_ICON,
            "Hecho para teclado",
            "Busca productos, negocios y acciones.".to_string(),
            Some(shortcut_keys),
            t,
        ));

    let mut theme_pills = row()
        .key("onb-theme-pills")
        .role("radiogroup")
        .label("Tema")
        .center_y()
        .flex_wrap()
        .gap(5.0);
    for style in ThemeStyle::ALL {
        let key = match style {
            ThemeStyle::Mono => "onb-mono",
            ThemeStyle::Color => "onb-color",
            ThemeStyle::Emerald => "onb-emerald",
            ThemeStyle::Sunset => "onb-sunset",
            ThemeStyle::Violet => "onb-violet",
        };
        theme_pills = theme_pills.child(theme_option_pill(
            key,
            style,
            s.theme_style == style,
            t,
            move |state: &mut State| state.set_theme_style(style),
        ));
    }

    let prefs = col()
        .key("onboarding-prefs")
        .w_full()
        .gap(10.0)
        .child(
            row()
                .key("onb-theme-group")
                .role("radiogroup")
                .label("Tema")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Tema").font(theme::CAPTION).color(t.text_secondary))
                .child(theme_pills),
        )
        .child(
            row()
                .key("onb-appearance-group")
                .role("radiogroup")
                .label("Apariencia")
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
                        .role("radiogroup")
                        .label("Apariencia")
                        .center_y()
                        .gap(6.0)
                        .child(option_pill(
                            "onb-system",
                            "Sistema",
                            "Apariencia Sistema",
                            s.appearance == Appearance::System,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::System),
                        ))
                        .child(option_pill(
                            "onb-light",
                            "Claro",
                            "Apariencia Claro",
                            s.appearance == Appearance::Light,
                            t,
                            |state: &mut State| state.set_appearance(Appearance::Light),
                        ))
                        .child(option_pill(
                            "onb-dark",
                            "Oscuro",
                            "Apariencia Oscuro",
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

    let start = crate::rune_fx::plastic(interactive(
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
    ));
    let start = if s.experimental_metal {
        crate::rune_fx::metal_frame(start, crate::ui::CONTROL_RADIUS, false, t, !s.reduce_motion)
    } else {
        start
    };

    let footer_hint = row()
        .key("onb-footer-hint")
        .center_y()
        .gap(7.0)
        .child(shortcut_keycap("Esc", t))
        .child(
            text("Se aplica al instante")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );
    let footer = row()
        .key("onboarding-footer")
        .w_full()
        .px(22.0)
        .pt(6.0)
        .pb(18.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .child(footer_hint)
        .child(row().center_y().gap(8.0).child(skip).child(start));

    let dialog = col()
        .key("onboarding-dialog")
        .role("dialog")
        .label("Bienvenida a Lumon Desktop")
        .w(660.0)
        .h(520.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(if s.experimental_glass {
            t.panel.alpha(0.86)
        } else {
            t.panel
        })
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 44.0, theme::shadow(t))
        .clip_rounded(20.0)
        .modal_tx(true, |state: &mut State, _tx| {
            state.onboarding = false;
            state.landing = false;
        })
        .child(hero_band(
            t,
            !s.reduce_motion,
            s.experimental_aurora,
            s.experimental_wow,
            s.experimental_metal,
            s.theme_style,
        ))
        .child(body)
        .child(footer);

    row()
        .key("modal-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .backdrop_blur(rune::BackdropBlur::new(16.0))
        .fill(t.scrim)
        .child(dialog)
}

/// Layered header band: accent wash, radial glow, a slowly sweeping conic
/// sheen and a panel-tone veil behind the brand mark and welcome copy. Clipped
/// to the band's own rounded box (top corners match the dialog radius) so the
/// layers never spill into the body; the wash fades to the panel tone before
/// the bottom edge, and the veil keeps the copy legible while leaving the
/// ambience visible to the right. All ambient layers are inert.
fn hero_band(
    t: &Tokens,
    animate: bool,
    show_aurora: bool,
    wow: bool,
    metal: bool,
    style: ThemeStyle,
) -> El {
    let boost = if wow { 1.3 } else { 1.0 };
    let aurora = if show_aurora {
        rune_fx::aurora(
            AuroraSpec::new(
                [t.panel, t.hero_from, rune_fx::aurora_hue(t, style), t.hero_to],
                0.76 * boost,
                animate,
            )
            .speed(if wow { 0.32 } else { 0.24 })
            .seed(1.7),
        )
    } else {
        el().inert().fill(t.panel).linear_gradient(
            1.6,
            [(0.0, t.panel), (0.55, t.hero_from), (1.0, t.panel)],
        )
    }
    .key("onb-aurora")
    .absolute(0.0, 0.0)
    .w_full()
    .h_full();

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
        .looping(LoopSpec::conic_angle(18.0))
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
                (0.0, t.panel.alpha(0.86)),
                (0.40, t.panel.alpha(0.76)),
                (0.68, t.panel.alpha(0.0)),
                (1.0, t.panel.alpha(0.0)),
            ],
        )
        .inert();

    // Right-side colour wash + contour lines so the hero reads as a composed
    // Rune scene even in a compact 124 pt band; kept on the non-copy side.
    let hue = rune_fx::aurora_hue(t, style);
    let right_wash = el()
        .key("onb-right-wash")
        .inert()
        .absolute(300.0, -70.0)
        .size(420.0, 260.0)
        .radial_gradient(
            [0.5, 0.5],
            190.0,
            [
                (0.0, hue.alpha(if t.canvas.luminance() < 0.5 { 0.42 } else { 0.30 })),
                (0.5, hue.alpha(if t.canvas.luminance() < 0.5 { 0.14 } else { 0.10 })),
                (1.0, hue.alpha(0.0)),
            ],
        );
    let contours = canvas(
        Shape::new()
            .stroke_path(
                &Path::from_svg("M 0 70 C 70 20 120 100 190 58 C 262 16 320 78 390 44"),
                1.2,
                LineCap::Round,
                t.accent_text.alpha(0.28),
            )
            .stroke_path(
                &Path::from_svg("M 0 88 C 76 42 128 116 196 76 C 266 36 328 92 390 64"),
                1.0,
                LineCap::Round,
                t.accent_text.alpha(0.16),
            ),
    )
    .key("onb-contours")
    .inert()
    .absolute(286.0, 2.0)
    .size(390.0, 120.0);

    let brand_mark = if metal {
        rune_fx::brand_orb(32.0, t, style, animate)
    } else {
        el().size(32.0, 32.0)
            .center()
            .child(icon(&BEACON, 24.0).color(t.brand))
    };
    let heading = text("Bienvenido a Lumon Desktop")
        .font(theme::PRODUCT_TITLE)
        .color(t.text);
    let heading = if wow {
        rune_fx::holo_text(heading, t, animate, 0.65)
    } else {
        heading
    };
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
                .gap(9.0)
                .child(brand_mark.key("onb-brand-orb"))
                .child(
                    col()
                        .gap(0.0)
                        .child(text("LUMON").font(theme::EYEBROW).color(t.text))
                        .child(
                            text(format!("Rune Craft · v{}", crate::updater::current_version()))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                ),
        )
        .child(heading)
        .child(
            text("Tu barrio, tus negocios y tus pedidos en una app de escritorio nativa.")
                .font(theme::BODY)
                .color(t.text_secondary)
                .wrap(),
        );

    let craft_chip = row()
        .key("onb-craft-chip")
        .inert()
        .pin(None, Some(14.0), Some(16.0), None)
        .h(30.0)
        .px(9.0)
        .gap(7.0)
        .radius(15.0)
        .center_y()
        .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.35).contrast(1.02))
        .fill(t.panel.alpha(0.58))
        .border(1.0, t.control_border.alpha(0.42))
        .border_layout()
        .shadow(2.0, 8.0, theme::shadow(t).alpha(0.55))
        .child(if metal {
            rune_fx::brand_orb(18.0, t, style, animate)
        } else {
            el().size(18.0, 18.0)
                .center()
                .child(icon(&BEACON, 14.0).color(t.text))
        })
        .child(
            text(style.label())
                .font(theme::CHIP_SUB)
                .color(t.text),
        );

    row()
        .key("onb-hero")
        .w_full()
        .h(126.0)
        .fill(t.panel)
        .corners([24.0, 24.0, 0.0, 0.0])
        .clip_rounded(24.0)
        .child(aurora)
        .child(wash)
        .child(glow)
        .child(sheen)
        .child(veil)
        .child(right_wash)
        .child(contours)
        .child(content)
        .child(craft_chip)
}

/// Keycap chip matching the Ajustes shortcut anatomy, for decorative shortcut
/// hints inside the onboarding feature row.
fn shortcut_keycap(label: &'static str, t: &Tokens) -> El {
    crate::rune_fx::plastic(
        row()
            .key(format!("onb-keycap-{label}"))
            .h(22.0)
            .min_w(22.0)
            .px(7.0)
            .radius(7.0)
            .center()
            .continuous_corners()
            .linear_gradient(1.57, [(0.0, t.panel_alt), (0.55, t.control), (1.0, t.control_strong)])
            .border(1.0, t.control_border)
            .border_layout()
            .shadow(2.0, 4.0, theme::shadow(t))
            .child(text(label).font(theme::CHIP_SUB).color(t.text)),
    )
}

/// Feature card row: accent-tinted icon tile, title and a concrete one-line
/// description, with an optional trailing element (used for keycap hints).
/// Tonal control surface with a 1px hairline and radius 14.
fn feature_row(
    key: &'static str,
    index: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    body: String,
    trailing: Option<El>,
    t: &Tokens,
) -> El {
    let mut card = row()
        .key(key)
        .w_full()
        .padding(11.0)
        .gap(10.0)
        .radius(16.0)
        .continuous_corners()
        .fill(if t.canvas.luminance() < 0.5 {
            t.control.alpha(0.82)
        } else {
            t.control.alpha(0.90)
        })
        .border(1.0, t.panel_border)
        .border_layout()
        .center_y()
        .child(
            el().size(36.0, 36.0)
                .shrink()
                .radius(11.0)
                .continuous_corners()
                .center()
                .linear_gradient(
                    2.2,
                    [(0.0, t.accent_soft), (1.0, t.control_strong)],
                )
                .border(1.0, t.accent_border.alpha(0.5))
                .border_layout()
                .shadow(2.0, 6.0, theme::shadow(t).alpha(0.45))
                .child(icon(glyph, 18.0).color(t.accent_text)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(text(title).font(theme::PANEL_TITLE).color(t.text)),
                )
                .child(text(body).font(theme::BODY).color(t.text_secondary).wrap()),
        );
    if let Some(trailing) = trailing {
        card = card.child(trailing);
    } else {
        card = card.child(
            el().size(26.0, 26.0)
                .shrink()
                .radius(13.0)
                .center()
                .fill(t.accent_soft)
                .border(1.0, t.accent_border.alpha(0.5))
                .border_layout()
                .child(
                    text(index)
                        .font(theme::CHIP_SUB)
                        .color(t.accent_text),
                ),
        );
    }
    card
}

/// Compact theme radio with a dark/light colourway dot, used in onboarding.
fn theme_option_pill(
    key: &'static str,
    style: ThemeStyle,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let dark = theme::tokens(true, style);
    let light = theme::tokens(false, style);
    let swatch = el()
        .size(16.0, 16.0)
        .radius(8.0)
        .linear_gradient(
            2.4,
            [
                (0.0, dark.accent),
                (0.46, dark.panel),
                (0.54, light.panel),
                (1.0, light.accent),
            ],
        )
        .border(1.0, if selected { t.accent_border } else { t.control_border })
        .border_layout()
        .shadow(1.0, 4.0, theme::shadow(t).alpha(0.55))
        .shrink();
    let pill = interactive(
        row()
            .key(key)
            .role("radio")
            .label(format!("Tema {}", style.label()))
            .help(style.description())
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(30.0)
            .px(9.0)
            .gap(6.0)
            .radius(15.0)
            .continuous_corners()
            .center_y()
            .fill(if selected { t.accent_soft } else { t.control })
            .border(1.0, if selected { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected { t.accent_wash } else { t.control_strong })
            .press_fill(if selected { t.accent_wash } else { t.control_strong })
            .on_press(on_press)
            .child(swatch)
            .child(
                text(style.label())
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.accent_text } else { t.text }),
            ),
    );
    if selected {
        pill.shadow(
            1.0,
            6.0,
            if t.canvas.luminance() < 0.5 {
                t.accent.alpha(0.26)
            } else {
                t.accent.alpha(0.14)
            },
        )
    } else {
        pill
    }
}

/// Pill toggle shared by the Tema and Apariencia groups; selected uses
/// accent_soft + accent_text + accent hairline, unselected sits on control.
fn option_pill(
    key: &'static str,
    label: &'static str,
    aria: &'static str,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("radio")
            .label(aria)
            .help(aria)
            .checked(selected)
            .focusable(true)
            .focus_ring(2.0, 2.0, t.focus)
            .press_on_return()
            .h(32.0)
            .px(14.0)
            .radius(16.0)
            .center_y()
            .fill(if selected { t.accent_soft } else { t.control })
            .border(1.0, if selected { t.accent_border } else { t.control_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_wash
            } else {
                t.control_strong
            })
            .press_fill(if selected {
                t.accent_wash
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(if selected {
                el().size(5.0, 5.0)
                    .radius(2.5)
                    .shrink()
                    .fill(t.accent_indicator)
            } else {
                el().size(5.0, 5.0)
                    .radius(2.5)
                    .shrink()
                    .fill(rune::Color::TRANSPARENT)
            })
            .child(text(label).font(theme::TAB_LABEL).color(if selected {
                t.accent_text
            } else {
                t.text
            })),
    )
}
