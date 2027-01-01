//! Every message leaves through this queue. It enters the transcript as soon as it is sent and
//! comes back if the agent refuses it. Messages written while the agent works go out one per
//! turn, in order, and wait for the user after an interruption or a failure.
use super::{ChatView, attachments::Attachments};
use crate::{chat::{Action, Prompt}, theme::palette};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Disableable, Icon, Sizable,
    button::{Button, ButtonVariants},
    input::InputContent,
};
use std::{collections::VecDeque, sync::Arc};

pub(super) struct Queued {
    content: InputContent,
    attachments: Attachments,
    prompt: Prompt,
}

#[derive(Default)]
pub(super) struct Queue {
    waiting: VecDeque<Queued>,
    /// The message the agent has not accepted yet, and its row in the transcript.
    sending: Option<(Queued, usize)>,
    paused: bool,
}

impl Queue {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.sending.is_none()
    }

    /// Only a finished answer releases the next message.
    pub fn turn_ended(&mut self, success: bool) {
        self.paused = !success;
    }

    pub fn accepted(&mut self) {
        self.sending = None;
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn thumbnails(&self) -> impl Iterator<Item = &Arc<Image>> {
        self.waiting.iter().chain(self.sending.as_ref().map(|(m, _)| m)).flat_map(|m| m.attachments.thumbnails())
    }
}

impl ChatView {
    pub(super) fn enqueue(&mut self, prompt: Prompt, w: &mut Window, cx: &mut Context<Self>) {
        let content = self.composer.read(cx).content();
        // A message written after a stop restarts an idle queue; one written during a turn waits.
        if !self.busy {
            self.queue.paused = false;
        }
        self.queue.waiting.push_back(Queued {
            content,
            attachments: self.attachments.take_for_recovery(),
            prompt,
        });
        self.clear_composer(w, cx);
        self.advance_queue(cx);
        cx.notify();
    }

    pub(super) fn advance_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue.paused || self.busy || self.awaiting_send || self.cancelling
            || !self.ready || !self.live || self.needs_input()
        {
            return;
        }
        let Some(message) = self.queue.waiting.pop_front() else { return };
        if self.dispatch(Action::Send(message.prompt.clone()), cx) {
            self.awaiting_send = true;
            self.options_open = false;
            self.editing = None;
            self.timeline.new_turn();
            let row = self.timeline.prompt(message.content.text(), message.attachments.sent_previews());
            self.start_work(cx);
            self.queue.sending = Some((message, row));
        } else {
            self.queue.waiting.push_front(message);
            self.queue.paused = true;
        }
        cx.notify();
    }

    /// Withdraw the message the agent did not take from the transcript to the head of the queue.
    pub(super) fn take_back(&mut self) -> bool {
        let Some((message, row)) = self.queue.sending.take() else { return false };
        self.timeline.withdraw(row);
        self.work_clock = None;
        self.queue.waiting.push_front(message);
        self.queue.paused = true;
        true
    }

    /// Return the next message to an empty composer, unless a newer draft is there.
    pub(super) fn restore_next(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.restore(0, w, cx);
    }

    fn edit_queued(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.restore(index, w, cx) {
            self.focus(w, cx);
        }
    }

    fn restore(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.has_draft {
            return false;
        }
        let Some(message) = self.queue.waiting.remove(index) else { return false };
        self.attachments = message.attachments;
        let end = message.content.text().len();
        self.composer.update(cx, |s, cx| {
            s.set_value(message.content, w, cx);
            s.set_selected_range(end..end, cx);
        });
        self.has_draft = true;
        self.recalled = None;
        cx.notify();
        true
    }

    pub(super) fn queue_panel(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let count = self.queue.waiting.len();
        if count == 0 {
            return None;
        }
        let noun = if count == 1 { "mensagem" } else { "mensagens" };
        let idle = self.live && self.ready && !self.busy && !self.awaiting_send && !self.needs_input();
        let paused = self.queue.paused && (idle || !self.live);
        let title = format!("{count} {noun} na fila{}", if paused { " · em pausa" } else { "" });
        let icon = |id: &'static str, index: usize, path: &'static str, label: &'static str| {
            Button::new((id, index)).ghost().small().size(px(26.)).rounded(px(6.))
                .icon(Icon::empty().path(path)).accessibility_label(label).tooltip(label)
        };
        let locked = self.has_draft || !self.live;
        let edit = if self.has_draft { "Envie ou apague o rascunho para editar" } else { "Editar mensagem da fila" };
        Some(
            div().id("chat-queue").role(Role::Group).aria_label(title.clone())
                .w_full().min_w_0().flex().flex_col().pb(px(4.))
                .child(
                    div().flex().items_center().justify_between().h(px(26.)).px(px(6.))
                        .text_size(px(13.)).text_color(rgb(palette().muted))
                        .child(title)
                        .when(paused && idle, |d| d.child(
                            Button::new("chat-queue-resume").ghost().small().label("Enviar agora")
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.queue.paused = false;
                                    v.advance_queue(cx);
                                    cx.notify();
                                })),
                        )),
                )
                .child(
                    div().id("chat-queue-rows").max_h(px(112.)).overflow_y_scroll().flex().flex_col()
                        .children(self.queue.waiting.iter().enumerate().map(|(index, message)| {
                            let preview = message.content.text().trim().lines().next().unwrap_or_default();
                            div().h(px(28.)).flex_none().w_full().min_w_0().flex().items_center().gap(px(4.)).pl(px(6.))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(13.))
                                    .child(SharedString::from(preview.to_owned())))
                                .child(
                                    icon("chat-queue-edit", index, "icons/pencil.svg", edit)
                                        .disabled(locked)
                                        .on_click(cx.listener(move |v, _, w, cx| v.edit_queued(index, w, cx))),
                                )
                                .child(
                                    icon("chat-queue-remove", index, "icons/x.svg", "Remover da fila")
                                        .on_click(cx.listener(move |v, _, _, cx| {
                                            v.queue.waiting.remove(index);
                                            cx.notify();
                                        })),
                                )
                        })),
                ),
        )
    }

    /// Walk through sent prompts. Only from an empty field or an untouched recalled prompt, so
    /// the arrows keep moving the caret in a draft.
    pub(super) fn recall_prompt(&mut self, older: bool, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let current = self.recalled.as_ref()
            .filter(|(_, text)| self.composer.read(cx).value().as_ref() == text.as_str())
            .map(|&(id, _)| id);
        if current.is_none() && (self.has_draft || !older) {
            return false;
        }
        let next = if older {
            let Some(next) = self.timeline.prompt_before(current) else { return current.is_some() };
            Some(next)
        } else {
            current.and_then(|id| self.timeline.prompt_after(id))
        };
        let text = next.as_ref().map_or("", |(_, text)| text.as_str());
        self.composer.update(cx, |s, cx| {
            s.set_value(text.to_owned(), w, cx);
            s.set_selected_range(text.len()..text.len(), cx);
        });
        self.has_draft = !text.is_empty();
        self.attachments.reset();
        self.recalled = next;
        self.completion.reset_target();
        cx.notify();
        true
    }
}
