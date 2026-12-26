//! In-app notifications — titlebar bell capsule + drop-down notice panel.
//!
//! Notices are session-local (real data only): orders, favourites and system
//! messages are pushed through [`push`]. The bell capsule in the titlebar
//! toggles a popover card pinned below the titlebar at the top-right, listing
//! the newest notices first (capped at 20) with an unread count on the bell
//! and a per-row unread dot. Depth is tonal only: 1px hairline, zero shadows.

use rune::{Align, Curve, Easing, El, Icon, ScrollSpec, Transition, col, el, icon, row, text};

use crate::State;
use crate::icons::{BELL_ICON, HEART_ICON, INFO_ICON, TRUCK_ICON};
use crate::theme::{self, Tokens};
use crate::view::interactive;

const MAX_NOTICES: usize = 20;
const UNREAD_CAP: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Order,
    Favorite,
    System,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub kind: NoticeKind,
    pub read: bool,
}

/// Add a notice at the front of the list (newest first) and cap the history.
pub fn push(
    state: &mut State,
    _tx: &mut rune::Tx,
    title: impl Into<String>,
    detail: impl Into<String>,
    kind: NoticeKind,
) {
    state.notice_seq += 1;
    state.notifications.insert(
        0,
        Notice {
            id: state.notice_seq,
            title: title.into(),
            detail: detail.into(),
            kind,
            read: false,
        },
    );
    state.notifications.truncate(MAX_NOTICES);
}

fn unread_count(s: &State) -> usize {
    s.notifications.iter().filter(|notice| !notice.read).count()
}

fn kind_icon(kind: NoticeKind) -> &'static Icon {
    match kind {
        NoticeKind::Order => &TRUCK_ICON,
        NoticeKind::Favorite => &HEART_ICON,
        NoticeKind::System => &INFO_ICON,
    }
}

/// Titlebar bell capsule: toggles the notifications popover and shows the
/// unread count capped at "9+".
pub fn bell_button(s: &State, t: &Tokens) -> El {
    let unread = unread_count(s);
    let open = s.notifications_open;
    let mut button = interactive(
        el().key("notif-bell")
            .role("button")
            .label(format!("Avisos, {unread} sin leer"))
            .help("Avisos")
            .has_popup(rune::HasPopup::Dialog)
            .controls("notif-panel")
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.focus)
            .no_window_drag()
            .size(32.0, 32.0)
            .radius(10.0)
            .center()
            .fill(if open { t.accent_soft } else { t.control })
            .border(1.0, if open { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.notifications_open = !state.notifications_open;
            })
            .child(icon(&BELL_ICON, 15.0).color(if open {
                t.accent_text
            } else {
                t.text_secondary
            })),
    );
    if unread > 0 {
        let count = if unread > UNREAD_CAP {
            format!("{UNREAD_CAP}+")
        } else {
            unread.to_string()
        };
        button = button.child(
            row()
                .key("notif-badge")
                .a11y_hidden()
                .absolute(18.0, -3.0)
                .min_w(14.0)
                .h(14.0)
                .px(3.0)
                .radius(7.0)
                .center()
                .fill(t.accent)
                .child(text(count).font(theme::CHIP_SUB).color(t.on_accent)),
        );
    }
    button
}

/// One notice row: leading 26px kind circle, title + wrapped detail, and an
/// accent dot while unread.
fn notice_row(notice: &Notice, t: &Tokens) -> El {
    let (fg, bg) = match notice.kind {
        NoticeKind::Order => (t.accent, t.accent_soft),
        NoticeKind::Favorite => (t.danger, t.danger_soft),
        NoticeKind::System => (t.info, t.info_soft),
    };
    let a11y_label = format!(
        "{} · {} — {}",
        if notice.read { "Leído" } else { "Sin leer" },
        notice.title,
        notice.detail
    );
    let notice_id = notice.id;
    let notice_kind = notice.kind;
    let mut row_el = row()
        .key(format!("notif-{}", notice_id))
        .role("button")
        .label(a11y_label)
        .fill(if notice.read { t.panel } else { t.control })
        .focusable(true)
        .press_on_return()
        .focus_ring(1.5, -1.5, t.focus)
        .hover(t.hover)
        .press(t.press)
        .hover_fill(t.control)
        .w_full()
        .px(14.0)
        .py(10.0)
        .gap(8.0)
        .items_start()
        .child(
            el().size(26.0, 26.0)
                .radius(13.0)
                .center()
                .fill(bg)
                .child(icon(kind_icon(notice.kind), 13.0).color(fg).a11y_hidden()),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(&notice.title)
                        .font(if notice.read { theme::NAV_LABEL } else { theme::CARD_TITLE })
                        .color(t.text)
                        .truncate()
                        .help_when_truncated(notice.title.clone()),
                )
                .child(
                    text(&notice.detail)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    if !notice.read {
        row_el = row_el.child(
            row().h(19.0).center_y().child(
                el().key(format!("notif-dot-{}", notice.id))
                    .a11y_hidden()
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(t.accent),
            ),
        );
    }
    interactive(row_el).on_press(move |state: &mut State| {
        if let Some(item) = state.notifications.iter_mut().find(|n| n.id == notice_id) {
            item.read = true;
        }
        state.notifications_open = false;
        let target = match notice_kind {
            NoticeKind::Order => 2,
            NoticeKind::Favorite => 3,
            NoticeKind::System => 0,
        };
        state.go_to(target);
    })
}

/// Notifications popover: pinned under the titlebar at the top-right, newest
/// notice first, with a read-all action and an honest empty state.
pub fn panel(s: &State, t: &Tokens) -> El {
    let unread = unread_count(s);
    let mut read_all = row()
        .key("notif-read-all")
        .role("button")
        .label("Marcar leídas")
        .aria_disabled(unread == 0)
        .focusable(unread > 0)
        .focus_ring(1.5, 1.0, t.focus)
        .h(24.0)
        .px(8.0)
        .radius(12.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            text("Marcar leídas")
                .font(theme::CHIP_SUB)
                .color(if unread > 0 {
                    t.accent_text
                } else {
                    t.text_secondary
                }),
        );
    if unread > 0 {
        read_all = read_all.autofocus().hover(t.hover).press(t.press).on_press(
            |state: &mut State, tx: &mut rune::Tx| {
                for notice in &mut state.notifications {
                    notice.read = true;
                }
                tx.announce("Avisos marcados como leídos", rune::LiveRegion::Polite);
            },
        );
    }

    let header = row()
        .key("notif-head")
        .w_full()
        .px(14.0)
        .py(10.0)
        .justify_between()
        .center_y()
        .child(text("Avisos").font(theme::PANEL_TITLE).color(t.text))
        .child(interactive(read_all));

    let mut list = col()
        .key("notif-list")
        .role("list")
        .w_full()
        .max_h(375.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0);

    if s.notifications.is_empty() {
        list = list.child(
            col()
                .key("notif-empty")
                .role("status")
                .label("Sin avisos. Aquí verás pedidos y novedades.")
                .focusable(true)
                .press_on_return()
                .no_focus_ring()
                .autofocus()
                .w_full()
                .py(28.0)
                .center()
                .gap(8.0)
                .child(icon(&BELL_ICON, 28.0).color(t.text_secondary).a11y_hidden())
                .child(text("Sin avisos").font(theme::PANEL_TITLE).color(t.text))
                .child(
                    text("Aquí verás pedidos y novedades.")
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .max_w(220.0)
                        .wrap()
                        .align(Align::Center),
                ),
        );
    } else {
        for (idx, notice) in s.notifications.iter().enumerate() {
            if idx > 0 {
                list = list.child(
                    el().key(format!("notif-sep-{}", notice.id))
                        .a11y_hidden()
                        .w_full()
                        .h(1.0)
                        .fill(t.panel_border),
                );
            }
            list = list.child(notice_row(notice, t));
        }
    }

    col()
        .key("notif-panel")
        .role("dialog")
        .label(format!("Avisos, {unread} sin leer"))
        .described_by("notif-empty")
        .on_escape(|state: &mut State, _tx: &mut rune::Tx| state.notifications_open = false)
        .focus_return("notif-bell")
        .pin(None, Some(46.0), Some(14.0), None)
        .w(340.0)
        .max_h(420.0)
        .radius(16.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(16.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.16, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .child(header)
        .child(el().key("notif-rule").w_full().h(1.0).fill(t.panel_border))
        .child(list)
}
