//! A native, per-tab conversation. Only a chat tab owns a receiver, editor and virtual list.
mod attachments;
mod body;
pub(crate) mod completion;
mod context_meter;
mod controls;
mod effort;
mod links;
mod local_commands;
mod mention_files;
mod model_identity;
mod model_palette;
mod question;
mod queue;
mod web;
mod timeline;
mod tools;
mod tracker;
mod transcript;

use crate::{
    attention::Attention,
    chat::{Action, Agent, ChatSession, Choice, Event, Kind, process::Job},
    chat_image,
    chrome::agent_logo,
    quota::{Provider, Reading},
    theme::palette,
};
use attachments::Attachments;
use completion::Completion;
use context_meter::ContextMeter;
use controls::{ModelPicker, Options};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Disableable, Icon, Sizable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{InputEvent, InputState, Textarea, TextareaState},
    scroll::Scrollbar,
};
use question::RequestText;
use queue::Queue;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use timeline::Timeline;
use tracker::Tracker;

/// The widest the conversation and its composer grow in a large window.
const COLUMN: f32 = 1120.;

/// Starting points for an empty conversation: what the button says and what it drafts.
const STARTERS: [(&str, &str, &str); 3] = [
    ("icons/folder-search.svg", "Entender o projeto", "Explique o que este projeto faz e como o código está organizado."),
    ("icons/git-compare.svg", "Revisar alterações", "Revise as alterações ainda não commitadas e aponte problemas."),
    ("icons/wrench.svg", "Corrigir um erro", "Investigue e corrija este erro: "),
];

pub(crate) enum ChatLifecycle { Attention(Attention), Closed, RecoverDraft }

/// Requests a new chat with this launch mode; never changes the current session.
pub struct ChangeAccess(pub bool);

/// Opens a project file the answer links to.
pub(crate) struct OpenFile(pub PathBuf);

/// Plan limits a running CLI reported, for the app-wide reading.
pub(crate) struct LiveLimits(pub Provider, pub Reading);

struct Question {
    serial: u64,
    id: String,
    text: RequestText,
    choices: Vec<Choice>,
    input: Option<Entity<InputState>>,
}

pub struct ChatView {
    tool: &'static str,
    session: ChatSession,
    _pump: Task<()>,
    timeline: Timeline,
    tracker: Option<Entity<Tracker>>,
    plan_expiry: Option<Task<()>>,
    composer: Entity<TextareaState>,
    completion: Completion,
    context_meter: ContextMeter,
    attachments: Attachments,
    image_support: Option<bool>,
    has_draft: bool,
    awaiting_send: bool,
    queue: Queue,
    /// The sent prompt shown in the field, to keep walking from it.
    recalled: Option<(usize, String)>,
    web: web::Delivery,
    ready: bool,
    live: bool,
    busy: bool,
    work_clock: Option<(Instant, Task<()>)>,
    cancelling: bool,
    options: Options,
    model_picker: Option<ModelPicker>,
    effort_picker: effort::Picker,
    options_open: bool,
    editing: Option<(String, Entity<InputState>)>,
    questions: VecDeque<Question>,
    ask_serial: u64,
}

impl EventEmitter<ChatLifecycle> for ChatView {}
impl EventEmitter<ChangeAccess> for ChatView {}
impl EventEmitter<OpenFile> for ChatView {}
impl EventEmitter<LiveLimits> for ChatView {}

impl ChatView {
    pub fn new(
        tool: &'static str,
        session: ChatSession,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(w, cx)
                .auto_grow(2, 12)
                .submit_on_enter(true)
                .placeholder("Pergunte ao agente… Use / para comandos ou @ para arquivos.")
        });
        cx.subscribe_in(
            &composer,
            w,
            |v, field, event: &InputEvent, w, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => v.send(w, cx),
                InputEvent::Change => {
                    let editor = field.read(cx);
                    let filled = editor.text().len() != 0;
                    let images_changed = v.attachments.sync(editor.tokens());
                    if images_changed || filled != v.has_draft {
                        v.has_draft = filled;
                        cx.notify();
                    }
                    v.sync_completion(true, w, cx);
                }
                InputEvent::Focus | InputEvent::Blur => v.sync_completion(true, w, cx),
                _ => {}
            },
        )
        .detach();
        // Selection changes (arrows, clicks, drag) need not emit a text-change event.
        cx.observe_in(&composer, w, |v, _, w, cx| v.sync_completion(false, w, cx))
            .detach();
        cx.on_release_in(w, |v, w, cx| {
            let images = v.timeline.images().chain(v.attachments.thumbnails()).chain(v.queue.thumbnails());
            chat_image::release(images, w, cx);
        })
        .detach();
        let events = session.events.clone();
        let pump = cx.spawn_in(w, async move |this, cx| {
            while let Ok(first) = events.recv().await {
                // Drain an already queued burst within a UI time budget, rather than
                // adding another 16 ms of delay for every 512 tiny protocol frames.
                let deadline = Instant::now() + Duration::from_millis(4);
                let batch = std::iter::once(first).chain(std::iter::from_fn(|| {
                    (Instant::now() < deadline)
                        .then(|| events.try_recv().ok())
                        .flatten()
                }));
                let live = this.update_in(cx, |v: &mut Self, w, cx| {
                    v.receive(batch, w, cx);
                    cx.notify();
                    v.live
                });
                if !matches!(live, Ok(true)) {
                    return;
                }
                // No idle polling. Bound repaints during a stream without delaying its first token.
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
            }
            let _ = this.update_in(cx, |v, _, cx| {
                v.disconnected(cx);
                v.close("A conexão com o agente foi encerrada.".into(), cx)
            });
        });
        Self {
            tool,
            session,
            _pump: pump,
            timeline: Timeline::new(),
            tracker: None,
            plan_expiry: None,
            composer,
            completion: Completion::new(),
            context_meter: ContextMeter::default(),
            attachments: Attachments::default(),
            image_support: None,
            has_draft: false,
            awaiting_send: false,
            queue: Queue::default(),
            recalled: None,
            web:Default::default(),
            ready: false,
            live: true,
            work_clock: None,
            busy: false,
            cancelling: false,
            options: Options::default(),
            model_picker: None,
            effort_picker: effort::Picker::new(cx),
            options_open: false,
            editing: None,
            questions: VecDeque::new(),
            ask_serial: 0,
        }
    }

    pub fn focus(&self, w: &mut Window, cx: &mut App) {
        w.focus(&self.composer.focus_handle(cx), cx);
    }
    pub fn running(&self) -> bool {
        self.live
    }
    pub(crate) fn resume_id(&self) -> Option<String> {
        self.session.resume_id().map(str::to_owned)
    }
    pub(crate) fn job(&self) -> &Arc<Job> {
        &self.session.job
    }

    pub(crate) fn web_state(&self)->&'static str {
        if !self.live {"Encerrada"} else if self.needs_input(){"Aguardando resposta"} else if self.cancelling {"Interrompendo"} else if self.busy {"Trabalhando"} else if !self.ready {"Iniciando"} else if self.awaiting_send {"Enviando"} else {"Disponível"}
    }
    pub(crate) fn needs_input(&self) -> bool {
        !self.questions.is_empty()
    }

    fn disconnected(&self, cx: &mut Context<Self>) {
        if self.live && !self.cancelling && (self.awaiting_send || self.busy || !self.ready) {
            cx.emit(ChatLifecycle::Attention(Attention::Failed));
        }
    }

    fn close(&mut self, reason: String, cx: &mut Context<Self>) {
        if !self.live {
            return;
        }
        self.live = false;
        self.web.closed();
        self.take_back();
        self.awaiting_send = false;
        self.close_pickers();
        self.finish_work();
        if let Some(tracker) = &self.tracker {
            tracker.update(cx, |t, cx| { t.disconnect(); cx.notify(); });
        }
        self.busy = false;
        self.options_open = false;
        self.editing = None;
        self.questions.clear();
        self.timeline
            .text(Kind::Info, String::new(), &reason, false);
        cx.emit(ChatLifecycle::Closed);
        cx.notify();
    }

    pub(crate) fn recover_draft_into(&mut self, target: &Entity<Self>, w: &mut Window, cx: &mut Context<Self>) {
        let content = self.composer.read(cx).content();
        let attachments = self.attachments.take_for_recovery();
        let has_draft = self.has_draft;
        self.queue.pause();
        // Capabilities, permissions, model, and conversation belong to the new
        // session. Only the unsent editor content and its original media move.
        target.update(cx, |v, cx| {
            v.attachments = attachments;
            v.composer.update(cx, |s, cx| s.set_value(content, w, cx));
            v.has_draft = has_draft;
            v.queue = std::mem::take(&mut self.queue);
            v.restore_next(w, cx);
            cx.notify();
        });
        self.composer.update(cx, |s, cx| s.set_value("", w, cx));
        self.has_draft = false;
        cx.notify();
    }

    fn receive(
        &mut self,
        events: impl Iterator<Item = Event>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut events = events.peekable();
        let had_questions = self.needs_input();
        while let Some(event) = events.next() {
            match event {
                Event::Plan(plan) => {
                    if !plan.is_empty() || self.tracker.is_some() {
                        let is_omp = self.session.agent == Agent::Omp;
                        let tracker = self.tracker.get_or_insert_with(|| cx.new(|_| Tracker::default()));
                        let (changed, until) = tracker.update(cx, |t, cx| {
                            let changed = t.replace_plan(plan, is_omp, Instant::now());
                            if changed { cx.notify(); }
                            (changed, t.plan_until())
                        });
                        if changed {
                            self.plan_expiry = until.map(|until| {
                                let tracker = tracker.clone();
                                cx.spawn(async move |view, cx| {
                                    cx.background_executor().timer(until.saturating_duration_since(Instant::now())).await;
                                    let _ = view.update(cx, |_, cx| {
                                        tracker.update(cx, |_, cx| cx.notify());
                                        cx.notify();
                                    });
                                })
                            });
                        }
                    }
                }
                Event::Worker(worker) => {
                    self.tracker.get_or_insert_with(|| cx.new(|_| Tracker::default()))
                        .update(cx, |t, cx| { t.update_worker(worker); cx.notify(); });
                }
                Event::Text {
                    kind,
                    key,
                    mut text,
                    mut append,
                } => {
                    // Coalesce consecutive deltas before touching the list's measurement tree.
                    while !key.is_empty()
                        && matches!(events.peek(), Some(Event::Text { kind: k, key: id, .. }) if *k == kind && *id == key)
                    {
                        if let Some(Event::Text {
                            text: next,
                            append: more,
                            ..
                        }) = events.next()
                        {
                            if more {
                                text.push_str(&next);
                            } else {
                                text = next;
                                append = false;
                            }
                        }
                    }
                    self.timeline.text(kind, key, &text, append);
                }
                Event::Code {
                    key,
                    mut path,
                    mut text,
                    mut append,
                    mut done,
                } => {
                    while !done
                        && matches!(events.peek(), Some(Event::Code { key: id, .. }) if *id == key)
                    {
                        if let Some(Event::Code {
                            path: next_path,
                            text: next,
                            append: more,
                            done: ended,
                            ..
                        }) = events.next()
                        {
                            if next_path.is_some() {
                                path = next_path;
                            }
                            if more {
                                text.push_str(&next);
                            } else {
                                text = next;
                                append = false;
                            }
                            done = ended;
                        }
                    }
                    self.timeline.code(key, path, &text, append, done);
                }
                Event::EndThought(key) => self.timeline.end_thought(&key),
                // Only the adapter knows if cancellation preceded completion on the wire.
                Event::FinalAnswer(key) => self.timeline.mark_final_answer(&key),
                Event::TurnFinished => {self.web.finished=true;cx.emit(ChatLifecycle::Attention(Attention::Finished))},
                Event::TurnFailed => {self.web.clear_queue();cx.emit(ChatLifecycle::Attention(Attention::Failed))},
                Event::ImageSupport(supported) => self.image_support = Some(supported),
                Event::Commands(commands) => self.completion.set_commands(commands),
                Event::ContextUsage { used, total } => self.context_meter.update(used, total),
                Event::RateLimits(reading) => match self.session.agent {
                    Agent::Codex => cx.emit(LiveLimits(Provider::Codex, reading)),
                    Agent::Claude => cx.emit(LiveLimits(Provider::Claude, reading)),
                    Agent::Omp | Agent::OpenCode => {}
                },
                Event::Ready => self.ready = true,
                Event::SendAccepted => {
                    if std::mem::take(&mut self.awaiting_send) {
                        if let Some(text)=self.web.accept(){
                            self.busy=true;
                            self.timeline.new_turn();
                            self.timeline.text(Kind::User,String::new(),&text,false);
                            self.start_work(cx);
                        } else {
                            self.queue.accepted();
                            self.busy = true;
                        }
                    }
                }
                Event::SendRejected | Event::SendCancelled => {
                    self.web.rejected();
                    if self.take_back() {
                        self.restore_next(w, cx);
                    }
                    if matches!(event, Event::SendRejected) && self.awaiting_send && !self.cancelling {
                        cx.emit(ChatLifecycle::Attention(Attention::Failed));
                    }
                    self.awaiting_send = false;
                    if !self.busy { self.cancelling = false; }
                }
                Event::InterruptRejected => self.cancelling = false,
                Event::Busy(busy) => {
                    if busy && !self.busy {
                        self.timeline.new_turn();
                        self.start_work(cx);
                    }
                    self.busy = busy;
                    if !busy {
                        self.queue.turn_ended(self.web.finished && !self.cancelling);
                        self.web.turn_ended();
                        self.finish_work();
                        self.cancelling = false;
                        self.questions.clear();
                    }
                }
                Event::Options(options) => {
                    if self.editing.as_ref().is_some_and(|(key, _)| {
                        !options
                            .iter()
                            .any(|s| s.key == *key && s.choices.is_empty())
                    }) {
                        self.editing = None;
                    }
                    let next = Options::new(options);
                    let model_changed = self.options.model_id() != next.model_id();
                    self.effort_picker.replace_options(
                        model_changed
                            || (next.levels().is_none() && next.speed().is_none()),
                    );
                    if model_changed && self.options.model_id().is_some() {
                        self.context_meter = ContextMeter::default();
                    }
                    self.options = next;
                    self.model_picker = self.new_model_picker(w, cx);
                }
                Event::Ask { id, title, choices } => {
                    self.close_pickers();
                    self.timeline.finish_thought();
                    self.ask_serial += 1;
                    let input = choices
                        .is_empty()
                        .then(|| cx.new(|cx| InputState::new(w, cx).placeholder("Sua resposta")));
                    let question = Question {
                        serial: self.ask_serial,
                        id,
                        text: RequestText::new(title),
                        choices,
                        input,
                    };
                    if let Some(old) = self.questions.iter_mut().find(|q| q.id == question.id) {
                        *old = question;
                    } else {
                        self.questions.push_back(question);
                    }
                }
                Event::DismissAsk(id) => self.questions.retain(|q| q.id != id),
                Event::Closed(reason) => {
                    self.disconnected(cx);
                    self.close(reason, cx);
                    return;
                }
            }
        }
        self.advance_web(cx);
        self.advance_queue(cx);
        // Notify once when a batch leaves the user newly blocked, not when it
        // refreshes an existing question or withdraws one before display.
        if !had_questions && self.needs_input() && !self.cancelling {
            cx.emit(ChatLifecycle::Attention(Attention::Input));
        }
    }

    fn dispatch(&mut self, a: Action, cx: &mut Context<Self>) -> bool {
        if !self.live {
            return false;
        }
        match self.session.act(a) {
            Ok(()) => true,
            Err(e) => {
                self.timeline.text(
                    Kind::Error,
                    String::new(),
                    &format!("Não foi possível enviar ao agente: {e}"),
                    false,
                );
                cx.notify();
                false
            }
        }
    }

    fn clear_composer(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |s, cx| s.set_value("", w, cx));
        self.has_draft = false;
        self.recalled = None;
        self.completion.reset_target();
    }

    fn start_with(&mut self, draft: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |s, cx| {
            s.set_value(draft, w, cx);
            s.set_selected_range(draft.len()..draft.len(), cx);
        });
        self.has_draft = true;
        self.focus(w, cx);
        cx.notify();
    }

    fn send(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.live {
            return;
        }
        let editor = self.composer.read(cx);
        let text = editor.value();
        if self.run_local_command(&text, w, cx) {
            return;
        }
        let spans = self.composer.read(cx).tokens();
        if text.trim().is_empty() {
            return;
        }
        self.attachments.sync(spans);
        if self.attachments.problem(self.image_support).is_some() {
            return;
        }
        let prompt = match self.attachments.prompt(&text, spans) {
            Ok(prompt) => prompt,
            Err(reason) => {
                self.timeline
                    .text(Kind::Error, String::new(), reason, false);
                cx.notify();
                return;
            }
        };
        self.enqueue(prompt, w, cx);
        self.focus(w, cx);
    }

    fn start_work(&mut self, cx: &mut Context<Self>) {
        self.close_pickers();
        let start = Instant::now();
        self.timeline.start_work();
        let tick = cx.spawn(async move |view, cx| {
            loop {
                let next = Duration::from_secs(start.elapsed().as_secs() + 1);
                cx.background_executor()
                    .timer(next.saturating_sub(start.elapsed()))
                    .await;
                if view
                    .update(cx, |v, cx| {
                        v.timeline.update_work(start.elapsed().as_secs(), false);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        self.work_clock = Some((start, tick));
    }

    fn finish_work(&mut self) {
        if let Some((start, _tick)) = self.work_clock.take() {
            self.timeline.update_work(start.elapsed().as_secs(), true);
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if (self.busy || self.awaiting_send) && !self.cancelling && self.dispatch(Action::Cancel, cx) {
            self.cancelling = true;
            self.web.clear_queue();
            cx.notify();
        }
    }

    fn status(&self, attachment_problem: Option<&'static str>) -> Option<(&'static str, u32)> {
        if !self.live {
            Some(("Encerrado", palette().faint))
        } else if !self.questions.is_empty() {
            Some(("Aguardando resposta", palette().git_modified))
        } else if self.cancelling {
            Some(("Interrompendo…", palette().git_modified))
        } else if self.busy || self.awaiting_send {
            Some(("Trabalhando…", palette().accent))
        } else if let Some(problem) = attachment_problem {
            Some((problem, palette().git_modified))
        } else if self.ready {
            None
        } else {
            Some(("Conectando…", palette().muted))
        }
    }
}

impl Render for ChatView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let attachment_problem = self.attachments.problem(self.image_support);
        let status = self.status(attachment_problem);
        let scale = w.scale_factor();
        // A new conversation lifts its composer under the greeting; the first message docks it.
        // The gap below is fixed, so panels opening in the composer push only the greeting up.
        let empty = self.timeline.is_empty();
        let body = if empty {
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .px(px(16.))
                .pb(px(18.))
                .text_center()
                .child(agent_logo(self.tool, 32., scale))
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(px(26.))
                        .line_height(px(34.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("Conversa com {}", self.tool)),
                )
                .when(!self.has_draft && self.live, |d| {
                    d.child(div().flex().flex_wrap().justify_center().gap(px(4.)).children(
                        STARTERS.map(|(icon, label, draft)| {
                            Button::new(label)
                                .ghost()
                                .h(px(32.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .text_size(px(14.))
                                .text_color(rgb(palette().muted))
                                .icon(Icon::empty().path(icon))
                                .label(label)
                                .on_click(cx.listener(move |v, _, w, cx| v.start_with(draft, w, cx)))
                        }),
                    ))
                })
                .into_any_element()
        } else {
            div()
                .relative()
                .min_h_0()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(
                    list(
                        self.timeline.list.clone(),
                        cx.processor(|v, row, _, cx| v.row(row, cx)),
                    )
                    .size_full()
                    .pb(px(12.)),
                )
                .child(Scrollbar::vertical(&self.timeline.list))
                .when(self.timeline.away_from_end(), |d| {
                    d.child(
                        div().absolute().bottom(px(10.)).left_0().right_0().flex().justify_center().child(
                            Button::new("chat-to-end")
                                .ghost()
                                .size(px(34.))
                                .rounded_full()
                                .bg(rgb(palette().raised))
                                .shadow_md()
                                .icon(Icon::empty().path("icons/arrow-down.svg"))
                                .accessibility_label("Ir para o fim da conversa")
                                .tooltip("Ir para o fim da conversa")
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.timeline.list.set_follow_mode(FollowMode::Tail);
                                    cx.notify();
                                })),
                        ),
                    )
                })
                .into_any_element()
        };
        let active = self.busy || self.awaiting_send;
        let stop = active && !self.cancelling;
        let can_send = self.has_draft && self.live && attachment_problem.is_none();
        let enabled = stop || (can_send && !active);
        let label = if active { "Interromper" } else { "Enviar" };
        let command = Button::new("chat-submit")
            .ghost()
            .when(enabled && !stop, |b| {
                let p = palette();
                b.custom(ButtonCustomVariant::new(cx)
                    .foreground(rgb(p.button_text()).into())
                    .hover(rgb(p.primary_hover).into())
                    .active(rgb(p.primary_hover).into()))
            })
            .small()
            .rounded_full()
            .size(px(32.))
            .flex_none()
            .accessibility_label(label)
            .disabled(!enabled)
            .tooltip(if self.cancelling {
                "Interrompendo…"
            } else if stop {
                "Interromper resposta · Esc"
            } else {
                "Enviar · Enter"
            })
            .bg(rgb(if stop {
                palette().selected
            } else if enabled {
                palette().primary
            } else {
                palette().line
            }))
            .text_color(rgb(if stop {
                palette().text
            } else if enabled {
                palette().button_text()
            } else {
                palette().faint
            }))
            .when(active, |button| {
                button.child(div().size(px(10.)).rounded(px(2.)).bg(rgb(palette().text)))
            })
            .when(!active, |button| {
                button.icon(Icon::empty().path("icons/arrow-up.svg"))
            })
            .on_click(cx.listener(
                move |v, _, w, cx| {
                    if stop { v.cancel(cx) } else { v.send(w, cx) }
                },
            ));
        // While the agent works the round button stops it, so a draft gets its own way out.
        let enqueue = (active && can_send).then(|| {
            Button::new("chat-enqueue")
                .small()
                .ghost()
                .h(px(32.))
                .px(px(10.))
                .rounded_full()
                .flex_none()
                .bg(rgb(palette().selected))
                .label("Pôr na fila")
                .accessibility_label("Enviar após este turno")
                .tooltip("Enviar após este turno · Enter")
                .on_click(cx.listener(|v, _, w, cx| v.send(w, cx)))
        });
        let paste_view = cx.weak_entity();
        let footer = div()
            .w_full()
            .max_w(px(COLUMN))
            .min_w_0()
            .rounded(px(20.))
            .bg(rgb(palette().raised))
            .px(px(12.))
            .pt(px(9.))
            .pb(px(9.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .when_some(self.tracker.as_ref().filter(|t| !t.read(cx).is_empty(Instant::now())), |d, t| {
                d.child(t.clone())
            })
            .when(self.options_open, |d| d.child(self.settings(cx)))
            .when_some(self.attachment_strip(cx), |d, strip| d.child(strip))
            .when_some(self.queue_panel(cx), |d, panel| d.child(panel))
            .when(!self.live && (self.has_draft || !self.queue.is_empty()), |d| d.child(
                Button::new("recover-chat-draft").small().ghost()
                    .label("Recuperar rascunho em novo chat")
                    .disabled(self.attachments.preparing())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ChatLifecycle::RecoverDraft)))
            ))
            .when_some(self.completion_panel(w, cx), |d, panel| d.child(panel))
            .child(
                self.completion_keys(cx)
                    .relative()
                    .w_full()
                    .pr(px(44.))
                    .child(
                        Textarea::new(&self.composer)
                            .token(completion::draft_token)
                            .on_paste(move |item, w, cx| {
                                paste_view
                                    .update(cx, |v, cx| v.paste_clipboard(item, w, cx))
                                    .unwrap_or(false)
                            })
                            .appearance(false)
                            .bordered(false)
                            .aria_label("Mensagem ao agente")
                            .disabled(!self.live),
                    )
                    .child(self.context_meter.render())
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .when((self.options.has_advanced() || self.options_open) && self.live, |d| {
                        d.child(self.advanced_toggle(cx))
                    })
                    .child(self.access_control(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .when_some(status, |d, (label, tone)| {
                                d.child(div().size(px(5.)).rounded_full().flex_none().bg(rgb(tone)))
                                    .child(div().truncate().text_size(px(13.)).text_color(rgb(palette().muted)).child(label))
                            }),
                    )
                    .child(self.profile_controls(scale, cx))
                    .children(enqueue)
                    .child(command),
            );
        div()
            .id("chat-view")
            .role(Role::Group)
            .aria_label("Conversa com o agente")
            .key_context("PhoenixChat")
            .text_color(rgb(palette().text))
            .bg(rgb(palette().panel))
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(body)
            .when_some(self.question(cx), |d, q| d.child(q))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_center()
                    .px(px(16.))
                    .pt(px(6.))
                    .pb(px(14.))
                    .child(footer),
            )
            .when(empty, |d| d.child(div().flex_shrink(1.).h(relative(0.35))))
    }
}
