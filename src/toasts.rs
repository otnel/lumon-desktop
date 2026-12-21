//! Transient bottom-right toasts.
//!
//! Toasts stack at the window's bottom-right corner as 44 px pills (tonal
//! elevation, 1 px hairline in the status colour, zero shadows), auto-dismiss
//! after 2.8 s via the app poll hook, and can be dismissed early with a press.
//! Each pill leads with a 22 px status circle, mounts on a fast opacity fade,
//! and SNAPPY motion keeps colour/state changes crisp.

use std::time::Duration;

use rune::tok::motion;
use rune::{Curve, Easing, El, Transition, col, el, icon, row, text};

use crate::State;
use crate::icons::{CHECK_CIRCLE_ICON, INFO_ICON, X_ICON};
use crate::theme::{self, Tokens};

const LIFETIME: Duration = Duration::from_millis(2800);
const MAX_VISIBLE: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub created: std::time::Instant,
}

/// Show a toast, keeping at most four visible, and schedule a poll wake-up for
/// its expiry.
pub fn push(state: &mut State, tx: &mut rune::Tx, text: impl Into<String>, kind: ToastKind) {
    state.toasts.push(Toast {
        text: text.into(),
        kind,
        created: std::time::Instant::now(),
    });
    if state.toasts.len() > MAX_VISIBLE {
        state.toasts.remove(0);
    }
    tx.wake_after(LIFETIME);
}

/// Drop expired toasts. Returns `true` when any entry was removed.
pub fn poll(state: &mut State) -> bool {
    let before = state.toasts.len();
    state.toasts.retain(|toast| toast.created.elapsed() < LIFETIME);
    state.toasts.len() != before
}

/// Bottom-right toast stack. Pinned out of flow so it overlays the shell
/// without taking layout room; each toast is a pressable status capsule.
pub fn view(s: &State, t: &Tokens) -> El {
    let mut stack = col()
        .key("toasts")
        .pin(None, None, Some(16.0), Some(24.0))
        .gap(8.0)
        .items_end();

    for (idx, toast) in s.toasts.iter().enumerate() {
        let (accent, soft, glyph) = match toast.kind {
            ToastKind::Success => (t.success, t.success_soft, &CHECK_CIRCLE_ICON),
            ToastKind::Info => (t.info, t.info_soft, &INFO_ICON),
            ToastKind::Error => (t.danger, t.danger_soft, &X_ICON),
        };

        stack = stack.child(
            row()
                .key(format!("toast-{idx}"))
                .role("status")
                .label(toast.text.clone())
                .h(44.0)
                .px(12.0)
                .radius(22.0)
                .gap(10.0)
                .center_y()
                .fill(t.panel)
                .border(1.0, accent)
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .motion(motion::SNAPPY)
                .transition(Transition::opacity())
                .transition_motion(
                    Curve::tween(0.16, Easing::EASE_OUT),
                    Curve::tween(0.12, Easing::EASE_OUT),
                )
                .on_press(move |state: &mut State| {
                    if idx < state.toasts.len() {
                        state.toasts.remove(idx);
                    }
                })
                .child(
                    el().size(22.0, 22.0)
                        .radius(11.0)
                        .fill(soft)
                        .center()
                        .shrink()
                        .child(icon(glyph, 12.0).color(accent)),
                )
                .child(
                    text(&toast.text)
                        .font(theme::NAV_LABEL)
                        .color(t.text)
                        .shrink(),
                )
                .child(
                    el().size(22.0, 22.0)
                        .radius(11.0)
                        .center()
                        .shrink()
                        .child(icon(&X_ICON, 12.0).color(t.text_secondary)),
                ),
        );
    }

    stack
}
