use super::{Action, ChatView};
use crate::{chat::Prompt, remote::Hub};
use anyhow::{Result, bail, ensure};
use gpui::{App, Context};
use serde_json::{Value, json};
use std::sync::{Arc, Weak};

#[derive(Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum DeliveryState {
    #[default]
    #[serde(rename = "")]
    Idle,
    #[serde(rename = "Aceito")]
    Accepted,
    #[serde(rename = "Envio solicitado")]
    Requested,
    #[serde(rename = "Aguardando envio")]
    Waiting,
    #[serde(rename = "Envio recusado")]
    Rejected,
    #[serde(rename = "Envio sem confirmação")]
    Unknown,
    #[serde(rename = "Reserva cancelada")]
    Cancelled,
}

struct Draft {
    text: String,
    skills: Vec<String>,
    device: String,
    hub: Weak<Hub>,
    initial: bool,
}
#[derive(Default)]
pub(super) struct Delivery {
    queued: Option<Draft>,
    pending: Option<Draft>,
    pub finished: bool,
    status: DeliveryState,
    operation: String,
}
impl Delivery {
    pub fn clear_queue(&mut self) {
        if self.queued.take().is_some() {
            self.status = DeliveryState::Cancelled
        }
        self.finished = false;
    }
    pub fn closed(&mut self) {
        self.clear_queue();
        if self.pending.take().is_some() {
            self.status = DeliveryState::Unknown
        }
    }
    pub fn accept(&mut self) -> Option<String> {
        let draft = self.pending.take()?;
        self.status = DeliveryState::Accepted;
        Some(draft.text)
    }
    pub fn rejected(&mut self) {
        if self.pending.take().is_some() {
            self.status = DeliveryState::Rejected
        }
    }
}
impl ChatView {
    pub(crate) fn discard_revoked(&mut self, cx: &mut Context<Self>) {
        if self.web.queued.as_ref().is_some_and(|draft| {
            !draft
                .hub
                .upgrade()
                .is_some_and(|h| h.authorized(&draft.device))
        }) {
            self.web.clear_queue();
            cx.notify();
        }
    }
    pub(super) fn advance_web(&mut self, cx: &mut Context<Self>) {
        let can_start = self
            .web
            .queued
            .as_ref()
            .is_some_and(|q| q.initial || self.web.finished);
        if !self.busy {
            self.web.finished = false;
        }
        if !can_start
            || !self.ready
            || self.busy
            || self.awaiting_send
            || self.cancelling
            || self.needs_input()
            || !self.live
        {
            return;
        }
        let mut draft = self.web.queued.take().unwrap();
        if draft
            .hub
            .upgrade()
            .is_some_and(|h| h.authorized(&draft.device))
            && {
                let mut prompt = Prompt::from(draft.text.as_str());
                prompt.selected_skills = std::mem::take(&mut draft.skills);
                self.dispatch(Action::Send(prompt), cx)
            }
        {
            self.awaiting_send = true;
            self.web.pending = Some(draft);
            self.web.status = DeliveryState::Requested;
        } else {
            self.web.status = DeliveryState::Rejected
        }
        cx.notify();
    }
    pub(crate) fn web_page(&self, before: Option<usize>, cx: &App) -> Value {
        let question=self.questions.front().map(|q|json!({"serial":q.serial,"text":q.text.full(),"choices":q.choices.iter().map(|c|c.label.as_str()).collect::<Vec<_>>()}));
        let tasks = self
            .tracker
            .as_ref()
            .map(|t| t.read(cx).web_rows())
            .unwrap_or_default();
        let can_send = self.live
            && self.ready
            && !self.awaiting_send
            && !self.cancelling
            && !self.needs_input()
            && self.web.queued.is_none();
        json!({
            "page":self.timeline.web_page(before),"question":question,"tasks":tasks,
            "context":self.context_meter.web_detail(),"state":self.web_state(),
            "send":can_send.then_some(if self.busy{"queue"}else{"send"}),
            "interrupt":self.live&&!self.cancelling&&(self.busy||self.awaiting_send),
            "delivery":self.web.status,"operation":self.web.operation,
            "accepted":self.web.status==DeliveryState::Accepted,
            "queued":self.web.queued.as_ref().map(|q|q.text.as_str())
        })
    }
    pub(crate) fn web_action(
        &mut self,
        op: &str,
        data: &Value,
        id: &str,
        hub: &Arc<Hub>,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        let text = data["text"].as_str().unwrap_or("");
        ensure!(self.live, "Sessão encerrada.");
        match op {
            "reply" => {
                let Some(q) = self
                    .questions
                    .front()
                    .filter(|q| Some(q.serial) == data["serial"].as_u64())
                else {
                    bail!("Pergunta indisponível.")
                };
                let (choice, shown) = if q.choices.is_empty() {
                    ensure!(!text.trim().is_empty(), "Resposta vazia.");
                    (text.to_owned(), text.to_owned())
                } else {
                    let Some(c) = data["choice"]
                        .as_u64()
                        .and_then(|i| q.choices.get(i as usize))
                    else {
                        bail!("Opção inválida.")
                    };
                    (c.id.clone(), c.label.clone())
                };
                ensure!(
                    self.deliver_answer(q.id.clone(), choice, shown, cx),
                    "Não foi possível responder."
                );
            }
            "cancel" => {
                self.cancel(cx);
                ensure!(self.cancelling, "Turno não interrompido.")
            }
            "unqueue" => self.web.clear_queue(),
            "send" | "queue" | "initial" => {
                ensure!(
                    !text.trim().is_empty()
                        && !matches!(text.split_whitespace().next(), Some("/config" | "/skills")),
                    "Mensagem vazia ou comando exclusivo do desktop."
                );
                ensure!(
                    self.web.queued.is_none() && !self.cancelling && !self.awaiting_send,
                    "Já existe uma mensagem pendente."
                );
                ensure!(
                    if op == "queue" {
                        self.busy
                    } else {
                        !self.busy && !self.needs_input() && (self.ready || op == "initial")
                    },
                    "O estado do agente mudou. Confira a sessão."
                );
                let mut skills = Vec::new();
                if let Some(tokens) = data["skills"].as_array() {
                    ensure!(tokens.len() <= 64, "Selecione até 64 skills por mensagem.");
                    for token in tokens.iter().filter_map(Value::as_str) {
                        ensure!(
                            self.completion.has_skill(token) && text.contains(token),
                            "Skill indisponível. Selecione novamente."
                        );
                        let name = &token[1..];
                        if !skills.iter().any(|s| s == name) {
                            skills.push(name.to_owned());
                        }
                    }
                }
                self.web.operation = data["operation"].as_str().unwrap_or_default().into();
                self.web.queued = Some(Draft {
                    text: text.to_owned(),
                    skills,
                    device: id.into(),
                    hub: Arc::downgrade(hub),
                    initial: op != "queue",
                });
                self.web.status = DeliveryState::Waiting;
                self.advance_web(cx);
            }
            _ => bail!("Ação desconhecida."),
        }
        cx.notify();
        Ok(json!({"delivery":self.web.status}))
    }
}
