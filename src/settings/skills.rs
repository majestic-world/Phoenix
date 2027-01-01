//! Preferences → Skills: what Phoenix publishes, what is installed, and the changes to it.
use super::{SettingsTab, card};
use crate::{
    Phoenix, dialog, modal,
    skills::{self, Change, Skill, Status, Survey},
    theme::palette,
    workspace::{action, pill, primary_action, wash},
};
use gpui::{prelude::*, *};
use gpui_kit::component::tooltip::Tooltip;
use std::time::{Duration, Instant};

/// Opening the tab again within this time shows what is already known.
const FRESH: Duration = Duration::from_secs(300);
const REPOSITORY: &str = "https://github.com/majestic-world/Phoenix/tree/main/skills";

#[derive(Default)]
pub(crate) struct SkillsPage {
    survey: Option<Survey>,
    checked: Option<Instant>,
    checking: bool,
    /// The one change in progress; the CLI rewrites a shared record, so they never overlap.
    busy: Option<(Change, Vec<String>)>,
    error: Option<String>,
}

fn names<'a>(skills: impl Iterator<Item = &'a Skill>) -> Vec<String> {
    skills.map(|skill| skill.name.clone()).collect()
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Phoenix {
    /// Read the skills when their tab shows, unless a recent answer is at hand.
    pub(super) fn open_skills(&mut self, cx: &mut Context<Self>) {
        if self.settings_tab == SettingsTab::Skills && self.skills.checked.is_none_or(|at| at.elapsed() > FRESH) {
            self.check_skills(cx);
        }
    }

    fn check_skills(&mut self, cx: &mut Context<Self>) {
        if self.skills.checking || self.skills.busy.is_some() {
            return;
        }
        self.skills.checking = true;
        self.skills.error = None;
        let catalog = self.skills.survey.as_ref().and_then(|survey| survey.catalog.clone());
        let task = cx.background_spawn(async move { skills::survey(catalog) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |v, cx| v.show_skills(result, cx));
        }).detach();
        cx.notify();
    }

    fn show_skills(&mut self, result: anyhow::Result<Survey>, cx: &mut Context<Self>) {
        let page = &mut self.skills;
        page.checking = false;
        match result {
            Ok(survey) => {
                // An answer without GitHub is worth asking again when the tab reopens.
                page.checked = survey.problem.is_none().then(Instant::now);
                page.survey = Some(survey);
            }
            Err(error) => page.error = Some(format!("{error:#}")),
        }
        cx.notify();
    }

    fn change_skills(&mut self, change: Change, names: Vec<String>, cx: &mut Context<Self>) {
        if names.is_empty() || self.skills.busy.is_some() || self.skills.checking {
            return;
        }
        self.skills.busy = Some((change, names.clone()));
        self.skills.error = None;
        let catalog = self.skills.survey.as_ref().and_then(|survey| survey.catalog.clone());
        let task = cx.background_spawn(async move {
            let result = skills::apply(change, &names);
            // Part of a failed change may have happened, so read the folders either way.
            (result, skills::survey(catalog))
        });
        cx.spawn(async move |this, cx| {
            let (result, survey) = task.await;
            let _ = this.update(cx, |v, cx| {
                v.skills.busy = None;
                v.show_skills(survey, cx);
                if let Err(error) = result {
                    v.skills.error = Some(format!("{error:#}"));
                }
            });
        }).detach();
        cx.notify();
    }

    fn confirm_skill(&mut self, change: Change, name: String, w: &mut Window, cx: &mut Context<Self>) {
        let (title, detail, label) = match change {
            Change::Remove => (
                format!("Remover a skill {name}?"),
                "Ela sai de todos os agentes, inclusive do Claude Code. Você pode instalá-la de novo por aqui.",
                "Remover",
            ),
            Change::Install => (
                format!("Substituir a skill {name}?"),
                "Já existe uma skill com esse nome que não veio do Phoenix. Os arquivos dela serão substituídos.",
                "Substituir",
            ),
        };
        modal::confirm(&title, detail, label, true, w, cx, move |v: &mut Self, _, cx| {
            v.change_skills(change, vec![name], cx);
        });
    }

    fn skill_row(&self, skill: &Skill, first: bool, cx: &Context<Self>) -> Div {
        let p = palette();
        let name = &skill.name;
        let idle = self.skills.busy.is_none() && !self.skills.checking;
        let working = self.skills.busy.as_ref().filter(|(_, names)| names.contains(name)).map(|(change, _)| *change);
        let (label, ink) = match skill.status {
            Status::Missing => ("Não instalada", p.muted),
            Status::Current => ("Instalada", p.git_added),
            Status::Outdated => ("Atualização disponível", p.git_modified),
            Status::Unverified => ("Instalada, não verificada", p.muted),
            Status::Withdrawn => ("Fora do catálogo", p.warning),
            Status::Foreign => ("De outra origem", p.warning),
        };
        let tag = |label: &'static str, ink: u32| pill(None, ink, wash(ink, 0.12)).text_size(px(12.)).h(px(20.)).child(label);
        let install = |label: &'static str| {
            let chosen = name.clone();
            let run = cx.listener(move |v, _: &ClickEvent, _, cx| {
                v.change_skills(Change::Install, vec![chosen.clone()], cx)
            });
            let id = format!("skill-install-{name}");
            // Only what needs attention stands out in a list that may be all missing.
            let button = if skill.installed() { primary_action(id, label, run) } else { action(id, label, run) };
            button.aria_label(format!("{label}: {name}"))
        };
        let confirm = |change: Change, label: &'static str| {
            let chosen = name.clone();
            action(format!("skill-{label}-{name}"), label, cx.listener(move |v, _, w, cx| {
                if v.skills.busy.is_none() && !v.skills.checking {
                    v.confirm_skill(change, chosen.clone(), w, cx)
                }
            })).aria_label(format!("{label}: {name}"))
        };
        let buttons = match working {
            Some(change) => {
                let progress = match change {
                    Change::Remove => "Removendo…",
                    Change::Install if skill.status == Status::Outdated => "Atualizando…",
                    Change::Install => "Instalando…",
                };
                div().id(SharedString::from(format!("skill-progress-{name}"))).role(Role::Status)
                    .aria_label(format!("{progress} {name}")).text_size(px(13.)).text_color(rgb(p.accent))
                    .child(progress).into_any_element()
            }
            None => div().flex().items_center().gap(px(8.)).when(!idle, |d| d.opacity(0.5))
                .children(match skill.status {
                    Status::Missing => Some(install("Instalar")),
                    Status::Outdated => Some(install("Atualizar")),
                    Status::Foreign => Some(confirm(Change::Install, "Substituir")),
                    _ if skill.partial() => Some(install("Completar")),
                    _ => None,
                })
                .when(skill.installed(), |d| d.child(confirm(Change::Remove, "Remover")))
                .into_any_element(),
        };
        let description: SharedString = match (skill.status, skill.description.as_str()) {
            (Status::Foreign, _) => "Uma skill com este nome já existe, mas não foi instalada a partir do Phoenix.".into(),
            (_, "") => "Descrição indisponível.".into(),
            (_, text) => text.to_owned().into(),
        };
        let full = description.clone();
        div().flex().items_center().gap(px(14.)).px(px(14.)).py(px(12.))
            .when(!first, |d| d.border_t_1().border_color(rgb(p.line)))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.))
                .child(div().flex().flex_wrap().items_center().gap(px(7.))
                    .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(name.clone()))
                    .child(tag(label, ink))
                    .when(skill.partial(), |d| {
                        d.child(tag(if skill.claude { "Só no Claude Code" } else { "Falta no Claude Code" }, p.warning))
                    })
                    .when(skill.manual, |d| d.child(tag("Uso manual", p.muted))))
                .child(div().id(SharedString::from(format!("skill-about-{name}")))
                    .text_size(px(13.)).line_height(px(18.)).text_color(rgb(p.muted)).line_clamp(2).text_ellipsis()
                    .child(description)
                    .tooltip(move |w, cx| Tooltip::new(full.clone()).build(w, cx))))
            .child(div().flex_none().child(buttons))
    }

    pub(super) fn skills_card(&self, cx: &Context<Self>) -> Div {
        let p = palette();
        let page = &self.skills;
        let all = page.survey.as_ref().map_or(&[][..], |survey| &survey.skills);
        let installed = all.iter().filter(|skill| skill.installed()).count();
        // Updating also completes what Claude Code is missing.
        let outdated = names(all.iter().filter(|skill| skill.status == Status::Outdated || skill.partial()));
        let missing = names(all.iter().filter(|skill| skill.status == Status::Missing));
        let summary: SharedString = if page.survey.is_none() {
            if page.checking { "Consultando o GitHub…".into() } else { "Ainda não verificado.".into() }
        } else {
            let mut parts = vec![count(installed, "instalada", "instaladas")];
            if !outdated.is_empty() { parts.push(count(outdated.len(), "para atualizar", "para atualizar")); }
            if !missing.is_empty() { parts.push(count(missing.len(), "não instalada", "não instaladas")); }
            parts.join(" · ").into()
        };
        let idle = !page.checking && page.busy.is_none();
        let bulk = |id: &'static str, label: String, names: Vec<String>| {
            primary_action(id, label, cx.listener(move |v, _, _, cx| {
                v.change_skills(Change::Install, names.clone(), cx)
            })).when(!idle, |b| b.opacity(0.5).cursor_default())
        };
        let problem = page.error.clone().or_else(|| {
            let survey = page.survey.as_ref()?;
            survey.problem.as_ref().map(|problem| format!("Catálogo não verificado. {problem}"))
        });
        card("Skills do Phoenix", "Instruções prontas para agentes, publicadas no repositório do Phoenix. A instalação é global: vale para todos os projetos, no Claude Code e nos agentes que leem a pasta .agents, como Codex, OpenCode e Oh My Pi.")
            .child(div().id("skills-summary").role(Role::Status).aria_label(summary.clone())
                .text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(summary))
            .child(div().flex().flex_wrap().items_center().gap(px(8.))
                .when(!outdated.is_empty(), |d| {
                    d.child(bulk("skills-update-all", format!("Atualizar todas ({})", outdated.len()), outdated))
                })
                .when(missing.len() > 1, |d| {
                    d.child(bulk("skills-install-all", format!("Instalar todas ({})", missing.len()), missing))
                })
                .child(action("skills-check", if page.checking { "Verificando…" } else { "Verificar agora" },
                    cx.listener(|v, _, _, cx| v.check_skills(cx))).when(!idle, |b| b.opacity(0.5).cursor_default()))
                .child(action("skills-repository", "Ver no GitHub", |_, _, cx| cx.open_url(REPOSITORY))))
            .children(problem.map(dialog::error))
            .when(!all.is_empty(), |d| {
                d.child(div().flex().flex_col().rounded(px(9.)).border_1().border_color(rgb(p.line)).bg(rgb(p.panel))
                    .children(all.iter().enumerate().map(|(ix, skill)| self.skill_row(skill, ix == 0, cx))))
            })
            .child(div().text_size(px(13.)).text_color(rgb(p.muted))
                .child("Instalar, atualizar e remover usa a CLI skills pelo npx e requer o Node.js. Sessões de agentes já abertas podem precisar ser reiniciadas."))
    }
}
