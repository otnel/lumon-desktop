//! Shared visual primitives for the Negocio (merchant) workspace and the
//! local Courier admin Fleet console.
//!
//! Keeps every merchant and Fleet operations screen on the same spacing
//! rhythm, card anatomy, type hierarchy and control sizing. Uses only LUMON
//! theme tokens: tonal depth, hairline borders, no shadows and accent reserved
//! for primary actions, selection, focus and active states.

use rune::{Align, El, Icon, ScrollSpec, col, el, icon, row, text, text_input};
use rune::TextEdit;

use crate::State;
use crate::theme::{self, Tokens};
use crate::view::interactive;

pub const PAGE_GAP: f32 = 24.0;
pub const CARD_PAD: f32 = 16.0;
pub const CARD_RADIUS: f32 = crate::ui::CARD_RADIUS;
pub const GRID_GAP: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Accent,
    Danger,
}

pub fn page_scroll(key: &'static str) -> El {
    col()
        .key(key)
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(20.0)
        .gap(PAGE_GAP)
        .px(4.0)
        .pt(4.0)
        .pb(8.0)
}

pub fn surface(key: &'static str, t: &Tokens) -> El {
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .padding(CARD_PAD)
        .gap(12.0)
        .radius(CARD_RADIUS)
        .continuous_corners()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(2.0, 8.0, theme::shadow(t).alpha(0.35))
}

pub fn page_header(
    key: &'static str,
    eyebrow: &'static str,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    actions: Option<El>,
    t: &Tokens,
) -> El {
    let title = title.into();
    let subtitle = subtitle.into();
    let mut left = col()
        .grow(1.0)
        .min_w(240.0)
        .gap(3.0);
    if !eyebrow.is_empty() {
        left = left.child(
            row()
                .center_y()
                .gap(6.0)
                .child(el().size(4.0, 4.0).radius(2.0).fill(t.accent_indicator))
                .child(
                    text(eyebrow.to_uppercase())
                        .font(theme::EYEBROW)
                        .color(t.text_secondary),
                ),
        );
    }
    left = left
        .child(
            text(title.clone())
                .font(theme::PRODUCT_TITLE)
                .color(t.text)
                .wrap()
                .max_lines(2)
                .help_when_truncated(title),
        );
    if !subtitle.is_empty() {
        left = left.child(
            text(subtitle)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .wrap()
                .max_lines(2),
        );
    }
    let mut header = row()
        .key(key)
        .w_full()
        .flex_wrap()
        .center_y()
        .justify_between()
        .gap(14.0)
        .child(left);
    if let Some(actions) = actions {
        header = header.child(
            row()
                .flex_wrap()
                .center_y()
                .gap(8.0)
                .child(actions),
        );
    }
    header
}

pub fn section_bar(
    key: &'static str,
    title: &'static str,
    count: String,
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
            text(title)
                .font(theme::SECTION_TITLE)
                .color(t.text)
                .truncate(),
        );
    if !count.is_empty() {
        left = left.child(crate::ui::count_text(count, t).shrink());
    }
    let mut bar = row()
        .key(key)
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(left);
    if let Some(action) = action {
        bar = bar.child(action);
    }
    bar
}

pub fn icon_tile(glyph: &'static Icon, size: f32, t: &Tokens) -> El {
    el()
        .size(size, size)
        .radius((size * 0.32).round())
        .continuous_corners()
        .center()
        .shrink()
        .fill(t.accent_soft)
        .border(1.0, t.accent_border.alpha(0.45))
        .border_layout()
        .shadow(1.0, 4.0, theme::shadow(t).alpha(0.35))
        .child(icon(glyph, (size * 0.46).round()).color(t.accent_text))
}

pub fn badge_keyed(
    key: impl Into<String> + rune::IntoMemoKey,
    label: impl Into<String>,
    tone: Tone,
    t: &Tokens,
) -> El {
    badge(label, tone, t).key(key)
}

pub fn badge(label: impl Into<String>, tone: Tone, t: &Tokens) -> El {
    let (fill, fg, dot) = match tone {
        Tone::Neutral => (t.control_strong, t.text, t.text_secondary),
        Tone::Success => (t.success_soft, t.success, t.success),
        Tone::Warning => (t.warning_soft, t.warning, t.warning),
        Tone::Accent => (t.accent_soft, t.accent_text, t.accent_border),
        Tone::Danger => (t.danger_soft, t.danger, t.danger),
    };
    row()
        .h(24.0)
        .px(9.0)
        .radius(12.0)
        .center_y()
        .gap(5.0)
        .shrink()
        .fill(fill)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
        .child(
            text(label.into())
                .font(theme::CHIP_SUB)
                .color(fg)
                .truncate(),
        )
}

pub fn meta_chip(glyph: &'static Icon, label: impl Into<String>, t: &Tokens) -> El {
    row()
        .h(24.0)
        .px(9.0)
        .radius(12.0)
        .center_y()
        .gap(5.0)
        .shrink()
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(icon(glyph, 12.0).color(t.text_secondary))
        .child(
            text(label.into())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .truncate(),
        )
}

pub fn info_note(copy: impl Into<String>, t: &Tokens) -> El {
    row()
        .w_full()
        .center_y()
        .gap(9.0)
        .padding(12.0)
        .radius(12.0)
        .fill(t.panel_alt)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.text_secondary).shrink())
        .child(
            text(copy.into())
                .font(theme::CHIP_SUB)
                .color(t.text_secondary)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

pub fn divider(t: &Tokens) -> El {
    el().w_full().h(1.0).fill(t.divider)
}

pub fn empty_state(
    key: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    body: &'static str,
    action: Option<El>,
    t: &Tokens,
) -> El {
    let mut card = col()
        .key(key)
        .w_full()
        .px(20.0)
        .py(34.0)
        .center()
        .gap(8.0)
        .radius(CARD_RADIUS)
        .continuous_corners()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            el().size(60.0, 60.0)
                .radius(19.0)
                .continuous_corners()
                .center()
                .radial_gradient(
                    [0.5, 0.4],
                    42.0,
                    [
                        (0.0, t.accent_soft),
                        (0.62, t.panel_alt),
                        (1.0, t.control),
                    ],
                )
                .border(1.0, t.panel_border)
                .border_layout()
                .shadow(3.0, 9.0, theme::shadow(t).alpha(0.5))
                .child(icon(glyph, 24.0).color(t.accent_text)),
        )
        .child(
            text(title)
                .font(theme::PANEL_TITLE)
                .color(t.text)
                .align(Align::Center),
        )
        .child(
            text(body)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .max_w(400.0)
                .wrap()
                .align(Align::Center),
        );
    if let Some(action) = action {
        card = card.child(action);
    }
    card
}

pub fn button<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    glyph: Option<&'static Icon>,
    primary: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    use crate::ui::{ButtonSize, ButtonTone, button};
    let tone = if primary {
        ButtonTone::Primary
    } else {
        ButtonTone::Secondary
    };
    button(
        key,
        label,
        glyph,
        tone,
        ButtonSize::Regular,
        None,
        t,
        on_press,
    )
}

pub fn icon_button<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    glyph: &'static Icon,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    icon_button_state(key, label, glyph, false, None, t, on_press)
}

pub fn icon_button_state<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    glyph: &'static Icon,
    disabled: bool,
    disabled_reason: Option<&'static str>,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let label = label.into();
    let base = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .size(34.0, 34.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .center()
        .shrink()
        .fill(if disabled { t.control } else { t.panel })
        .border(1.0, t.panel_border)
        .border_layout();
    if disabled {
        let mut out = base.disabled(true);
        if let Some(reason) = disabled_reason {
            out = out.help(reason);
        }
        return out.child(icon(glyph, 14.0).color(t.text_secondary));
    }
    interactive(
        base.focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| on_press(state)),
    )
    .child(icon(glyph, 14.0).color(t.text_secondary))
}

/// Minimal toggle switch used for admin settings. Hover changes colour only;
/// the knob is positioned by the checked state without a layout spring.
pub fn toggle_switch<K: Into<String> + rune::IntoMemoKey>(
    key: K,
    label: impl Into<String>,
    checked: bool,
    disabled: bool,
    t: &Tokens,
    on_toggle: impl Fn(&mut State) + 'static,
) -> El {
    let label = label.into();
    let knob = el()
        .size(18.0, 18.0)
        .radius(9.0)
        .fill(if disabled {
            t.text_secondary
        } else {
            t.panel
        })
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(1.0, 3.0, theme::shadow(t).alpha(0.55));
    let mut track = row()
        .key(key)
        .role("switch")
        .label(label.clone())
        .checked(checked)
        .focusable(!disabled)
        .w(40.0)
        .h(22.0)
        .padding(2.0)
        .radius(11.0)
        .continuous_corners()
        .center_y()
        .shrink()
        .fill(if checked {
            if disabled { t.control_strong } else { t.accent }
        } else {
            t.control_strong
        })
        .border(1.0, if checked { t.accent_indicator } else { t.control_border })
        .border_layout()
        .shadow(
            1.0,
            5.0,
            if checked && !disabled {
                t.accent.alpha(0.30)
            } else {
                theme::shadow(t).alpha(0.30)
            },
        );
    if checked {
        track = track.child(el().grow(1.0)).child(knob);
    } else {
        track = track.child(knob).child(el().grow(1.0));
    }
    if disabled {
        return track.disabled(true).help(label);
    }
    interactive(
        track
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .hover_fill(if checked { t.accent_hover } else { t.hover })
            .press_fill(if checked {
                t.accent_press
            } else {
                t.control_strong
            })
            .on_press(move |state: &mut State| on_toggle(state)),
    )
}

/// One labelled admin toggle row: title + short detail on the left, switch
/// aligned on the right. Returns the row so callers can place it in a card.
pub fn toggle_row(
    key: &'static str,
    title: impl Into<String>,
    detail: impl Into<String>,
    checked: bool,
    disabled: bool,
    t: &Tokens,
    on_toggle: impl Fn(&mut State) + 'static,
) -> El {
    let title = title.into();
    let detail = detail.into();
    let mut row = row()
        .key(format!("{key}-row"))
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .padding(10.0)
        .radius(12.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title.clone())
                        .font(theme::CARD_TITLE)
                        .color(if disabled { t.text_secondary } else { t.text })
                        .truncate(),
                )
                .child(
                    text(detail.clone())
                        .font(theme::CHIP_SUB)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        )
        .child(toggle_switch(
            key,
            title,
            checked,
            disabled,
            t,
            on_toggle,
        ));
    if disabled {
        row = row.help(detail);
    }
    row
}

pub fn field(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    edit: &TextEdit,
    bind: fn(&mut State) -> Option<&mut TextEdit>,
    multiline: bool,
    t: &Tokens,
) -> El {
    let mut input = text_input(edit, theme::BODY)
        .key(key)
        .label(label)
        .placeholder(placeholder, t.text_secondary)
        .color(t.text)
        .align_y(Align::Center)
        .grow(1.0)
        .shrink()
        .h(if multiline { 84.0 } else { 40.0 })
        .on_edit_opt(bind);
    if !multiline {
        input = input.single_line();
    }
    col()
        .w_full()
        .min_w(0.0)
        .gap(7.0)
        .child(text(label).font(theme::CARD_TITLE).color(t.text))
        .child(
            row()
                .w_full()
                .radius(crate::ui::CONTROL_RADIUS)
                .fill(t.panel)
                .border(1.0, t.panel_border)
                .border_layout()
                .focus_within_ring(1.5, 0.0, t.focus)
                .px(14.0)
                .py(if multiline { 10.0 } else { 0.0 })
                .child(input),
        )
}

pub fn modal_shell(
    key: &'static str,
    eyebrow: &'static str,
    title: impl Into<String>,
    glyph: &'static Icon,
    width: f32,
    close_key: &'static str,
    close_fn: fn(&mut State),
    t: &Tokens,
) -> El {
    let title = title.into();
    col()
        .key(key)
        .role("dialog")
        .label(title.clone())
        .w(width)
        .max_w(640.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .backdrop_blur(rune::BackdropBlur::new(16.0).saturate(1.35).contrast(1.02))
        .fill(t.panel.alpha(0.90))
        .border(1.0, t.panel_border)
        .border_layout()
        .continuous_corners()
        .shadow(18.0, 42.0, theme::shadow(t))
        .clip_rounded(crate::ui::DIALOG_RADIUS)
        .modal_tx(true, move |state: &mut State, _tx| close_fn(state))
        .on_escape(move |state: &mut State, _tx| close_fn(state))
        .padding(22.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .center_y()
                        .gap(12.0)
                        .child(icon_tile(glyph, 36.0, t))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(eyebrow)
                                        .font(theme::EYEBROW)
                                        .color(t.accent_text)
                                        .truncate(),
                                )
                                .child(
                                    text(title)
                                        .font(theme::SECTION_TITLE)
                                        .color(t.text)
                                        .truncate(),
                                ),
                        ),
                )
                .child(icon_button(
                    close_key,
                    "Cerrar",
                    &crate::icons::X_ICON,
                    t,
                    move |state| close_fn(state),
                )),
        )
}

pub fn modal_error(key: &'static str, error: &str, t: &Tokens) -> El {
    row()
        .key(key)
        .role("alert")
        .w_full()
        .px(13.0)
        .py(10.0)
        .radius(12.0)
        .fill(t.danger_soft)
        .border(1.0, t.danger)
        .border_layout()
        .child(
            text(error.to_string())
                .font(theme::CHIP_TITLE)
                .color(t.danger)
                .wrap(),
        )
}

pub fn modal_actions(
    cancel_key: &'static str,
    cancel_label: &'static str,
    cancel: impl Fn(&mut State) + 'static,
    save_key: &'static str,
    save_label: &'static str,
    save: impl Fn(&mut State) + 'static,
    t: &Tokens,
) -> El {
    col().w_full().gap(14.0).child(divider(t)).child(
        row()
            .w_full()
            .center_y()
            .justify_end()
            .flex_wrap()
            .gap(8.0)
            .child(button(cancel_key, cancel_label, None, false, t, cancel))
            .child(crate::ui::button_tx(
                save_key,
                save_label,
                None,
                crate::ui::ButtonTone::Primary,
                crate::ui::ButtonSize::Regular,
                None,
                t,
                move |state, tx| {
                    save(state);
                    let m = &state.merchant;
                    if state.role == crate::Role::Negocio
                        && m.promo_draft.is_none()
                        && m.hours_draft.is_none()
                        && m.team_draft.is_none()
                        && m.category_draft.is_none()
                        && !m.business_edit_open
                    {
                        crate::toasts::push(
                            state,
                            tx,
                            "Cambios guardados",
                            crate::toasts::ToastKind::Success,
                        );
                    }
                },
            )),
    )
}

pub fn sentence_case(value: &str) -> String {
    let mut chars = value.trim().chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::new();
    out.extend(first.to_uppercase());
    out.push_str(&chars.as_str().to_lowercase());
    out
}

pub struct Metric {
    pub key: &'static str,
    pub eyebrow: &'static str,
    pub value: String,
    pub detail: String,
    pub icon: &'static Icon,
}

pub fn metric_grid(key: &'static str, tiles: [Metric; 4], t: &Tokens) -> El {
    metric_grid_min(key, tiles, 230.0, t)
}

pub fn metric_grid_min(
    key: &'static str,
    tiles: [Metric; 4],
    min_col: f32,
    t: &Tokens,
) -> El {
    let mut out = el()
        .key(key)
        .w_full()
        .auto_fit_columns(min_col)
        .gap(GRID_GAP);
    for tile in tiles {
        out = out.child(metric_tile(tile, t));
    }
    out
}

fn metric_tile(metric: Metric, t: &Tokens) -> El {
    col()
        .key(metric.key)
        .min_w(0.0)
        .min_h(116.0)
        .padding(14.0)
        .gap(8.0)
        .radius(CARD_RADIUS)
        .continuous_corners()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .shadow(2.0, 8.0, theme::shadow(t).alpha(0.35))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(sentence_case(metric.eyebrow))
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(icon_tile(metric.icon, 30.0, t)),
        )
        .child(
            row()
                .center_y()
                .gap(7.0)
                .child(
                    el().w(3.0)
                        .h(18.0)
                        .radius(1.5)
                        .shrink()
                        .fill(t.accent_indicator),
                )
                .child(
                    text(metric.value)
                        .font(theme::STAT)
                        .color(t.text)
                        .truncate(),
                ),
        )
        .child(
            text(metric.detail)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .truncate(),
        )
}
