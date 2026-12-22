//! Temporary customer↔courier chat panel.
//!
//! The panel opens automatically only while an active delivery order exists and
//! disappears when the order ends. Messages live in session state
//! (`State::chat_messages`) and are never persisted.

use rune::{
    Align, Curve, Easing, El, EnterKeyHint, ScrollSpec, Transition, col, el, icon, row, text,
    text_input,
};

use crate::State;
use crate::icons::{CHAT_ICON, CHEVRON_RIGHT_ICON, INFO_ICON, SEND_ICON};
use crate::theme::{self, Tokens};
use crate::view::interactive;

/// One message in the temporary delivery chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    pub from_me: bool,
    pub text: String,
}

const TEMPLATES: [&str; 3] = ["¿Dónde estás?", "Ya bajo", "Dejar en portería"];

/// Full right-hand panel for the temporary customer↔courier chat.
pub fn panel(s: &State, t: &Tokens) -> El {
    col()
        .key("panel-right")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .radius(18.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .padding(14.0)
        .gap(12.0)
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.18, Easing::EASE_OUT),
            Curve::tween(0.12, Easing::EASE_OUT),
        )
        .child(header(t))
        .child(info_banner(t))
        .child(messages(s, t))
        .child(templates_row(t))
        .child(composer(s, t))
}

fn header(t: &Tokens) -> El {
    let status = row()
        .key("chat-status")
        .role("status")
        .label("Chat temporal entre cliente y courier")
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .radius(14.0)
        .center_y()
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
        .child(
            text("Cliente ↔ Courier")
                .font(theme::CAPTION)
                .color(t.text_secondary),
        )
        .child(icon(&CHAT_ICON, 13.0).color(t.text_secondary));

    let collapse = interactive(
        el().key("chat-collapse")
            .role("button")
            .label("Ocultar chat")
            .help("Ocultar chat")
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 1.0, t.accent)
            .size(28.0, 28.0)
            .radius(8.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(t.control_strong)
            .on_press(|state: &mut State, tx: &mut rune::Tx| {
                state.chat_collapsed = true;
                let ring = tx.focus_visible();
                tx.focus_when_shown("chat-expand", ring);
            })
            .child(icon(&CHEVRON_RIGHT_ICON, 15.0).color(t.text_secondary)),
    );

    row()
        .key("right-header")
        .w_full()
        .h(34.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .min_w(0.0)
                .child(
                    text("PEDIDO ACTIVO")
                        .font(theme::EYEBROW)
                        .color(t.accent_text),
                )
                .child(text("Chat temporal").font(theme::PANEL_TITLE).color(t.text)),
        )
        .child(row().center_y().gap(6.0).child(status).child(collapse))
}

fn info_banner(t: &Tokens) -> El {
    row()
        .key("chat-info")
        .w_full()
        .padding(10.0)
        .radius(12.0)
        .fill(t.accent_soft)
        .gap(8.0)
        .center_y()
        .child(icon(&INFO_ICON, 14.0).color(t.accent_text))
        .child(
            text("Los mensajes se borran al terminar la entrega. Sin historial permanente.")
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}

fn messages(s: &State, t: &Tokens) -> El {
    if s.chat_messages.is_empty() {
        return col()
            .key("chat-messages")
            .role("status")
            .label("Sin mensajes todavía. Saluda al courier o coordina la entrega.")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .center()
            .gap(8.0)
            .child(icon(&CHAT_ICON, 34.0).color(t.brand).a11y_hidden())
            .child(
                text("Sin mensajes todavía")
                    .font(theme::PANEL_TITLE)
                    .color(t.text)
                    .align(Align::Center),
            )
            .child(
                text("Saluda al courier o coordina la entrega.")
                    .font(theme::BODY)
                    .color(t.text_secondary)
                    .max_w(280.0)
                    .wrap()
                    .align(Align::Center),
            );
    }

    let mut list = col()
        .key("chat-messages")
        .role("log")
        .label("Mensajes del chat")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::stick_bottom())
        .scroll_edge_fade(16.0)
        .gap(8.0);

    for (idx, message) in s.chat_messages.iter().enumerate() {
        if message.from_me {
            list = list.child(
                row()
                    .key(format!("chat-row-{idx}"))
                    .w_full()
                    .justify_end()
                    .child(
                        col()
                            .key(format!("chat-msg-{idx}"))
                            .label(format!("Tú: {}", message.text))
                            .max_w_frac(0.78)
                            .gap(2.0)
                            .child(
                                col()
                                    .key(format!("chat-bubble-{idx}"))
                                    .corners([14.0, 14.0, 4.0, 14.0])
                                    .px(12.0)
                                    .py(8.0)
                                    .fill(t.accent)
                                    .child(
                                        text(&message.text)
                                            .font(theme::BODY)
                                            .color(t.on_accent)
                                            .wrap(),
                                    ),
                            )
                            .child(
                                text("Tú · ahora")
                                    .font(theme::CAPTION)
                                    .color(t.text_secondary)
                                    .align(Align::End),
                            ),
                    ),
            );
        } else {
            list = list.child(
                row().key(format!("chat-row-{idx}")).w_full().child(
                    col()
                        .key(format!("chat-msg-{idx}"))
                        .label(format!("Courier: {}", message.text))
                        .max_w_frac(0.78)
                        .gap(2.0)
                        .child(
                            col()
                                .key(format!("chat-bubble-{idx}"))
                                .corners([14.0, 14.0, 14.0, 4.0])
                                .px(12.0)
                                .py(8.0)
                                .fill(t.control)
                                .border(1.0, t.panel_border)
                                .border_layout()
                                .child(text(&message.text).font(theme::BODY).color(t.text).wrap()),
                        )
                        .child(
                            text("Courier · ahora")
                                .font(theme::CAPTION)
                                .color(t.text_secondary),
                        ),
                ),
            );
        }
    }
    list
}

fn templates_row(t: &Tokens) -> El {
    let mut templates = row().key("chat-templates").w_full().flex_wrap().gap(6.0);
    for (idx, label) in TEMPLATES.iter().enumerate() {
        let label = *label;
        templates = templates.child(interactive(
            row()
                .key(format!("chat-tpl-{idx}"))
                .role("button")
                .label(label)
                .focusable(true)
                .press_on_return()
                .focus_ring(1.5, 1.0, t.accent)
                .h(28.0)
                .px(10.0)
                .radius(14.0)
                .center_y()
                .fill(t.control)
                .border(1.0, t.panel_border)
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .hover_fill(t.control_strong)
                .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                    state.draft.replace_text(label);
                    let ring = tx.focus_visible();
                    tx.focus("draft", ring);
                })
                .child(text(label).font(theme::TAB_LABEL).color(t.text)),
        ));
    }
    templates
}

/// Append the trimmed draft to the transcript and clear the composer.
fn send_draft(state: &mut State) {
    let body = state.draft.text.trim().to_string();
    if body.is_empty() {
        return;
    }
    state.chat_messages.push(ChatMessage {
        from_me: true,
        text: body,
    });
    state.draft.replace_text("");
}

fn composer(s: &State, t: &Tokens) -> El {
    let has_text = !s.draft.text.trim().is_empty();
    let (send_fill, send_edge, send_hover, send_press, send_fg) = if has_text {
        (
            t.accent,
            t.accent,
            t.accent_hover,
            t.accent_press,
            t.on_accent,
        )
    } else {
        (
            t.control,
            t.panel_border,
            t.control,
            t.control,
            t.text_secondary,
        )
    };

    let send = interactive(
        el().key("chat-send")
            .role("button")
            .label("Enviar mensaje")
            .help("Enviar mensaje")
            .help_keys(["Enter"])
            .aria_disabled(!has_text)
            .focusable(true)
            .press_on_return()
            .focus_ring(1.5, 2.0, t.accent)
            .size(34.0, 34.0)
            .radius(17.0)
            .center()
            .fill(send_fill)
            .border(1.0, send_edge)
            .border_layout()
            .hover_fill(send_hover)
            .press_fill(send_press)
            .on_press(|state: &mut State| send_draft(state))
            .child(icon(&SEND_ICON, 16.0).color(send_fg)),
    );

    row()
        .key("composer")
        .w_full()
        .h(46.0)
        .radius(23.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.accent)
        .focus_within_ring_except("chat-send")
        .pl(15.0)
        .pr(6.0)
        .gap(8.0)
        .center_y()
        .child(
            text_input(&s.draft, theme::BODY)
                .key("draft")
                .label("Mensaje para el chat temporal")
                .placeholder("Escribe un mensaje…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(40.0)
                .single_line()
                .enter_key_hint(EnterKeyHint::Send)
                .on_edit(|state: &mut State| &mut state.draft)
                .on_submit(|state: &mut State, _tx: &mut rune::Tx| send_draft(state)),
        )
        .child(send)
}
