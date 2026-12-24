//! Shared Quiet Interface primitives used across the app.
//!
//! One hierarchy per view: page title → section title → item title → metadata.
//! Accent is reserved for primary actions and active state; hover is colour-only.

use rune::{El, col, row, text};

use crate::State;
use crate::theme::{self, Tokens};
use crate::view::interactive;

pub const CARD_RADIUS: f32 = 14.0;
pub const POPOVER_RADIUS: f32 = 16.0;
pub const DIALOG_RADIUS: f32 = 20.0;
pub const CONTROL_RADIUS: f32 = 10.0;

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
        .gap(10.0)
        .child(
            text(title.into())
                .font(theme::SECTION_TITLE)
                .color(t.text)
                .truncate(),
        );
    if let Some(count) = count
        && !count.is_empty()
    {
        left = left.child(
            text(count)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .truncate(),
        );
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
    text(label.into())
        .font(theme::CAPTION)
        .color(t.text_secondary)
}

pub fn focus_control(e: El, t: &Tokens) -> El {
    e.focus_ring(2.0, 2.0, t.accent)
}

pub fn focus_compact(e: El, t: &Tokens) -> El {
    e.focus_ring(1.5, 1.0, t.accent)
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
            .focus_ring(2.0, 2.0, t.accent)
            .h(30.0)
            .px(8.0)
            .gap(4.0)
            .radius(10.0)
            .center_y()
            .fill(t.canvas)
            .hover(t.hover)
            .press(t.press)
            .on_press(on_press)
            .child(
                text(label)
                    .font(theme::TAB_LABEL)
                    .color(t.text_secondary),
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
        .child(rune::icon(glyph, 32.0).color(t.text_secondary))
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
