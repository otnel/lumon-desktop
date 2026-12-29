//! Shared Quiet Interface primitives used across the app.
//!
//! One hierarchy per view: page title → section title → item title → metadata.
//! Accent is reserved for primary actions and active state; hover is colour-only.

use rune::{Color, El, col, el, icon, row, text};

use crate::State;
use crate::theme::{self, Tokens};
use crate::view::interactive;

/// Transient panel choices, cleared at profile boundaries.
#[derive(Default)]
pub struct Disclosure {
    pub filters: [bool; 5],
    pub narrow_filters: bool,
    /// Compact Explorar rows instead of the default photo grid.
    pub explore_list: bool,
    pub categories: bool,
    pub product_query: rune::TextEdit,
    pub courier_query: rune::TextEdit,
    pub product_removal: Option<(usize, u32)>,
    pub promotion_removal: Option<(usize, u32)>,
    pub product_page: Option<(String, usize)>,
    pub confirmation: Option<crate::settings::Reset>,
}

pub fn disclosure(
    key: &'static str,
    title: &str,
    open: bool,
    t: &Tokens,
    toggle: impl Fn(&mut State) + 'static,
) -> El {
    let action = if open { "Contraer" } else { "Expandir" };
    let arrow = if open {
        &crate::icons::CHEVRON_DOWN_ICON
    } else {
        &crate::icons::CHEVRON_RIGHT_ICON
    };
    interactive(
        row()
            .key(key)
            .role("button")
            .label(format!("{action} {title}"))
            .help(format!("{action} {title}"))
            .focusable(true)
            .press_on_return()
            .expanded(open)
            .focus_ring(2.0, -2.0, t.focus)
            .w_full()
            .h(32.0)
            .px(4.0)
            .gap(6.0)
            .center_y()
            .radius(CONTROL_RADIUS)
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| toggle(state))
            .child(
                text(title.to_owned())
                    .font(theme::CARD_TITLE)
                    .color(t.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                el().size(24.0, 24.0)
                    .radius(8.0)
                    .shrink()
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .center()
                    .child(icon(arrow, 13.0).color(t.text_secondary)),
            ),
    )
}

/// Horizontal strip of cards/pills. A discrete mouse wheel translates to
/// horizontal scroll natively (`scroll_x_wheel`), a precise trackpad gesture
/// is translated in `on_wheel`, and mouse drag scrolls too, so every strip is
/// reachable even without a visible scrollbar.
pub fn rail(key: &'static str) -> El {
    row()
        .key(key)
        .w_full()
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_mouse_drag(true)
        .scroll_snap_type(rune::ScrollSnapType::x_proximity())
        .scroll_edge_fade(24.0)
        .on_wheel(move |_state: &mut State, e: rune::WheelEvent, tx: &mut rune::Tx| -> bool {
            if e.dx == 0.0 && e.dy == 0.0 {
                return false;
            }
            // Wheel (discrete or precise) and horizontal swipes both drive the
            // strip: vertical wheel becomes horizontal scroll instead of being
            // swallowed by the enclosing page.
            let delta = if e.dx != 0.0 {
                -f64::from(e.dx)
            } else {
                -f64::from(e.dy)
            };
            tx.scroll_by_f64(key, Some(delta), None);
            true
        })
}

/// Accessible previous/next controls for a horizontal rail, placed in its
/// section header. Each button scrolls the named viewport by one comfortable
/// page (~two cards) and is keyboard/pointer operable like any button.
pub fn rail_nav(rail_key: &'static str, t: &Tokens) -> El {
    let button = |suffix: &'static str,
                  label: &'static str,
                  glyph: &'static rune::Icon,
                  delta: f64| {
        interactive(
            el().key(format!("{rail_key}-nav-{suffix}"))
                .role("button")
                .label(label)
                .help(label)
                .focusable(true)
                .press_on_return()
                .focus_ring(1.5, 1.0, t.focus)
                .size(30.0, 30.0)
                .radius(15.0)
                .continuous_corners()
                .center()
                .fill(rune::Color::TRANSPARENT)
                .border(1.0, t.panel_border.alpha(0.55))
                .border_layout()
                .hover(t.hover)
                .hover_fill(t.control)
                .press(t.press)
                .on_press(move |_state: &mut State, tx: &mut rune::Tx| {
                    tx.scroll_by_f64(rail_key, Some(delta), None);
                })
                .child(icon(glyph, 14.0).color(t.text_secondary)),
        )
    };
    row()
        .key(format!("{rail_key}-nav"))
        .shrink()
        .center_y()
        .gap(4.0)
        .child(button(
            "prev",
            "Desplazar a la izquierda",
            &crate::icons::CHEVRON_LEFT_ICON,
            -420.0,
        ))
        .child(button(
            "next",
            "Desplazar a la derecha",
            &crate::icons::CHEVRON_RIGHT_ICON,
            420.0,
        ))
}

pub fn rail_item(item: El) -> El {
    item.scroll_snap_align_xy(rune::ScrollSnapAlign::Start, rune::ScrollSnapAlign::None)
}

/// Integer widths avoid rounding a final virtual column out of the viewport.
pub fn grid_width(available: f32, minimum: f32) -> f32 {
    let gap = 12.0;
    let columns = ((available + gap) / (minimum + gap)).floor().max(1.0);
    ((available + gap) / columns - gap).floor().max(1.0)
}

pub const CARD_RADIUS: f32 = 18.0;
pub const POPOVER_RADIUS: f32 = 20.0;
pub const DIALOG_RADIUS: f32 = 26.0;
pub const CONTROL_RADIUS: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Regular,
    Compact,
}

/// Canonical Quiet button. One accent action per region; disabled controls
/// always carry a reason; danger is tonal (soft fill + danger border/ink).
pub fn button<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    glyph: Option<&'static rune::Icon>,
    tone: ButtonTone,
    size: ButtonSize,
    disabled_reason: Option<&'static str>,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    button_tx(
        key,
        label,
        glyph,
        tone,
        size,
        disabled_reason,
        t,
        move |s, _| on_press(s),
    )
}

pub fn button_tx<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    glyph: Option<&'static rune::Icon>,
    tone: ButtonTone,
    size: ButtonSize,
    disabled_reason: Option<&'static str>,
    t: &Tokens,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let label = label.into();
    let height = match (size, tone) {
        (ButtonSize::Compact, _) => 32.0,
        (ButtonSize::Regular, ButtonTone::Primary) => 44.0,
        (ButtonSize::Regular, _) => 40.0,
    };
    let (fill, fg, border, hover_fill, press_fill, font) = match tone {
        ButtonTone::Primary => (
            t.accent,
            t.on_accent,
            t.accent,
            t.accent_hover,
            t.accent_press,
            theme::BUTTON,
        ),
        ButtonTone::Secondary => (
            t.panel,
            t.text,
            t.control_border,
            t.control_strong,
            t.press,
            theme::TAB_LABEL,
        ),
        ButtonTone::Quiet => (
            t.canvas,
            t.text_secondary,
            t.control_border,
            t.hover,
            t.press,
            theme::TAB_LABEL,
        ),
        ButtonTone::Danger => (
            t.danger_soft,
            t.danger,
            t.danger,
            t.control_strong,
            t.press,
            theme::TAB_LABEL,
        ),
    };
    let muted = disabled_reason.is_some();
    let mut base = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .h(height)
        .px(if size == ButtonSize::Compact {
            12.0
        } else {
            16.0
        })
        .gap(6.0)
        .radius(CONTROL_RADIUS)
        .continuous_corners()
        .center_y()
        .justify_center()
        .shrink()
        .fill(if muted { t.control } else { fill })
        .border(1.0, if muted { t.panel_border } else { border })
        .border_layout();
    if let Some(glyph) = glyph {
        let ink = if muted { t.text_secondary } else { fg };
        if matches!(tone, ButtonTone::Primary) && !muted {
            base = base.child(
                el().size(22.0, 22.0)
                    .radius(11.0)
                    .shrink()
                    .center()
                    .fill(t.on_accent.alpha(0.16))
                    .child(icon(glyph, 13.0).color(ink)),
            );
        } else {
            base = base.child(icon(glyph, 14.0).color(ink));
        }
    }
    base =
        base.child(
            text(label.clone())
                .font(font)
                .color(if muted { t.text_secondary } else { fg }),
        );
    if let Some(reason) = disabled_reason {
        return base
            .disabled(true)
            .help(reason)
            .label(format!("{} · {reason}", label));
    }
    let mut button = interactive(
        base.focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .hover_fill(hover_fill)
            .hover_border(if tone == ButtonTone::Primary { t.accent_hover } else { fg })
            .press_fill(press_fill)
            .on_press(on_press),
    );
    // Ambient warm shadow only; no coloured glow or specular halo.
    button = match tone {
        ButtonTone::Primary => button.shadow(2.0, 10.0, theme::shadow(t).alpha(0.80)),
        ButtonTone::Secondary | ButtonTone::Danger => {
            button.shadow(1.0, 4.0, theme::shadow(t).alpha(0.65))
        }
        ButtonTone::Quiet => button,
    };
    if tone != ButtonTone::Quiet {
        crate::rune_fx::plastic(button)
    } else {
        button
    }
}

/// Canonical selected pill: accent_soft + accent_text + hairline. Hover is
/// colour-only; accent border is never used for selection.
pub fn choice_pill<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    aria: impl Into<String>,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let label = label.into();
    interactive(
        row()
            .key(key)
            .role("radio")
            .label(aria)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(12.0)
            .gap(6.0)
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
            .press_fill(if selected { t.accent_wash } else { t.press })
            .on_press(move |state: &mut State| on_press(state))
            .child(if selected {
                el().size(5.0, 5.0)
                    .radius(2.5)
                    .shrink()
                    .fill(t.accent_indicator)
            } else {
                el().size(5.0, 5.0).radius(2.5).shrink().fill(Color::TRANSPARENT)
            })
            .child(
                text(label)
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.accent_text } else { t.text }),
            ),
    )
}

/// Labelled choice group wrapper. Children are `choice_pill` / radio items.
pub fn choice_group<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    horizontal: bool,
    children: Vec<El>,
) -> El {
    let mut group = if horizontal { row() } else { col() };
    group = group.key(key).role("radiogroup").label(label).gap(6.0);
    for child in children {
        group = group.child(child);
    }
    group
}

/// Quiet section header: title, optional plain caption count, optional trailing
/// action. No decorative eyebrow, accent bar or count capsule.
pub fn section_header(
    key: impl Into<String> + rune::IntoMemoKey,
    title: impl Into<String>,
    count: Option<String>,
    action: Option<El>,
    t: &Tokens,
) -> El {
    let mut left = row()
        .grow(1.0)
        .min_w(0.0)
        .center_y()
        .gap(9.0)
        .child(
            el().w(3.0)
                .h(16.0)
                .radius(1.5)
                .shrink()
                .fill(t.accent_indicator),
        )
        .child(
            text(title.into())
                .font(theme::SECTION_TITLE)
                .color(t.text)
                .truncate(),
        );
    if let Some(count) = count
        && !count.is_empty()
    {
        left = left.child(count_text(count, t).shrink());
    }
    let mut header = row()
        .key(key)
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(left);
    if let Some(action) = action {
        header = header.child(action);
    }
    header
}

pub fn count_text(label: impl Into<String>, t: &Tokens) -> El {
    row()
        .h(22.0)
        .px(8.0)
        .radius(11.0)
        .shrink()
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text(label.into())
                .font(theme::CAPTION)
                .color(t.text_secondary),
        )
}

pub fn focus_control(e: El, t: &Tokens) -> El {
    e.focus_ring(2.0, 2.0, t.focus)
}

pub fn focus_compact(e: El, t: &Tokens) -> El {
    e.focus_ring(1.5, 1.0, t.focus)
}

/// Quiet text action used to close a bounded section ("Ver todos").
pub fn quiet_action(
    key: &'static str,
    label: impl Into<String>,
    aria: impl Into<String>,
    on_press: impl Fn(&mut State) + 'static,
    t: &Tokens,
) -> El {
    let label = label.into();
    let aria = aria.into();
    interactive(
        row()
            .key(key)
            .role("button")
            .label(aria)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(8.0)
            .gap(4.0)
            .radius(10.0)
            .center_y()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.panel_alt)
            .press(t.press)
            .on_press(on_press)
            .child(
                text(label)
                    .font(theme::TAB_LABEL)
                    .color(t.text),
            )
            .child(
                rune::icon(&crate::icons::CHEVRON_RIGHT_ICON, 13.0)
                    .color(t.text_secondary),
            ),
    )
}

/// Empty state block: icon + title + at most one short line + optional action.
pub fn empty_block(
    key: &'static str,
    glyph: &'static rune::Icon,
    title: impl Into<String>,
    hint: impl Into<String>,
    action: Option<El>,
    t: &Tokens,
) -> El {
    let title = title.into();
    let hint = hint.into();
    let mut body = col()
        .key(key)
        .role("status")
        .label(format!("{title}. {hint}"))
        .w_full()
        .py(28.0)
        .center()
        .gap(8.0)
        .child(
            el().size(64.0, 64.0)
                .shrink()
                .continuous_corners()
                .radius(20.0)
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
                .child(
                    el().size(44.0, 44.0)
                        .radius(14.0)
                        .center()
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(rune::icon(glyph, 24.0).color(t.accent_text)),
                ),
        )
        .child(text(title).font(theme::PANEL_TITLE).color(t.text));
    if !hint.is_empty() {
        body = body.child(
            text(hint)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .align(rune::Align::Center)
                .wrap(),
        );
    }
    if let Some(action) = action {
        body = body.child(action);
    }
    body
}
