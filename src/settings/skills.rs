//! Preferences → Skills: what Phoenix publishes, what is installed, and the changes to it.
use super::{page::Section, section};
use crate::{
    Phoenix, dialog, modal,
    skills::{self, Change, Skill, Status, Survey},
    theme::palette,
    workspace::{action, primary_action, wash},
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
    /// The skill whose whole description shows.
    expanded: Option<String>,
}

/// The groups of the list. Each says what its rows have in common, so only exceptions need words.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Attention,
    Installed,
    Available,
}

impl Group {
    fn of(skill: &Skill) -> Self {
        match skill.status {
            Status::Missing => Self::Available,
            Status::Outdated | Status::Withdrawn | Status::Foreign => Self::Attention,
            Status::Current | Status::Unverified if skill.partial() => Self::Attention,
            Status::Current | Status::Unverified => Self::Installed,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Attention => "Precisam de atenção",
            Self::Installed => "Instaladas",
            Self::Available => "Disponíveis",
        }
    }
}

/// An icon without a fill until the pointer or the keyboard reaches it.
fn tool(id: impl Into<SharedString>, label: impl Into<SharedString>, glyph: &'static str, hot: u32) -> Stateful<Div> {
    let (id, label) = (id.into(), label.into());
    let p = palette();
    div().id(ElementId::Name(id.clone())).group(id.clone()).role(Role::Button).aria_label(label.clone()).tab_index(0)
        .flex_none().size(px(28.)).flex().items_center().justify_center().rounded(px(6.)).cursor_pointer()
        .hover(|d| d.bg(rgb(palette().raised))).focus_visible(|d| d.bg(rgb(palette().focus)))
        .tooltip(move |w, cx| Tooltip::new(label.clone()).build(w, cx))
        .child(svg().path(glyph).size(px(15.)).text_color(rgb(p.muted)).group_hover(id, move |s| s.text_color(rgb(hot))))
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
        if self.shows_setting(Section::Skills) && self.skills.checked.is_none_or(|at| at.elapsed() > FRESH) {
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

    fn skill_row(&self, skill: &Skill, cx: &Context<Self>) -> Div {
        let p = palette();
        let name = &skill.name;
        let idle = self.skills.busy.is_none() && !self.skills.checking;
        let working = self.skills.busy.as_ref().filter(|(_, names)| names.contains(name)).map(|(change, _)| *change);
        let expanded = self.skills.expanded.as_ref() == Some(name);
        let (glyph, ink, state) = match skill.status {
            Status::Missing => ("icons/circle-dashed.svg", p.faint, "Não instalada"),
            Status::Outdated => ("icons/circle-arrow-up.svg", p.git_modified, "Atualização disponível"),
            Status::Withdrawn => ("icons/triangle-alert.svg", p.warning, "Fora do catálogo"),
            Status::Foreign => ("icons/triangle-alert.svg", p.warning, "De outra origem"),
            _ if skill.partial() => ("icons/triangle-alert.svg", p.warning,
                if skill.claude { "Só no Claude Code" } else { "Falta no Claude Code" }),
            Status::Current => ("icons/circle-check.svg", p.git_added, "Instalada"),
            Status::Unverified => ("icons/circle-check.svg", p.muted, "Não verificada"),
        };
        // What the group's title already says stays out of the row.
        let noted = !matches!(skill.status, Status::Missing | Status::Current) || skill.partial();
        let install = |label: &'static str| {
            let chosen = name.clone();
            action(format!("skill-install-{name}"), label, cx.listener(move |v, _, _, cx| {
                v.change_skills(Change::Install, vec![chosen.clone()], cx)
            })).aria_label(format!("{label}: {name}"))
        };
        let confirm = |change: Change| {
            let chosen = name.clone();
            cx.listener(move |v: &mut Self, _: &ClickEvent, w, cx| {
                if v.skills.busy.is_none() && !v.skills.checking {
                    v.confirm_skill(change, chosen.clone(), w, cx)
                }
            })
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
            None => div().flex().items_center().gap(px(4.)).when(!idle, |d| d.opacity(0.5))
                .children(match skill.status {
                    Status::Missing => Some(install("Instalar")),
                    Status::Outdated => Some(install("Atualizar")),
                    Status::Foreign => Some(action(format!("skill-replace-{name}"), "Substituir", confirm(Change::Install))
                        .aria_label(format!("Substituir: {name}"))),
                    _ if skill.partial() => Some(install("Completar")),
                    _ => None,
                })
                .when(skill.installed(), |d| d.child(
                    tool(format!("skill-remove-{name}"), format!("Remover: {name}"), "icons/trash.svg", p.git_deleted)
                        .on_click(confirm(Change::Remove))))
                .into_any_element(),
        };
        let description: SharedString = match (skill.status, skill.description.as_str()) {
            (Status::Foreign, _) => "Uma skill com este nome já existe, mas não foi instalada a partir do Phoenix.".into(),
            (_, "") => "Descrição indisponível.".into(),
            (_, text) => text.to_owned().into(),
        };
        let chosen = name.clone();
        let summary = div().id(SharedString::from(format!("skill-{name}"))).role(Role::Button)
            .aria_label(format!("{name}, {state}")).aria_description(description.clone()).aria_expanded(expanded)
            .tab_index(0).cursor_pointer().flex_1().min_w_0().flex().items_start().gap(px(12.))
            .pl(px(10.)).pr(px(8.)).py(px(9.)).rounded(px(8.))
            .focus_visible(|d| d.bg(rgb(palette().focus)))
            .on_click(cx.listener(move |v, _, _, cx| {
                v.skills.expanded = (!expanded).then(|| chosen.clone());
                cx.notify();
            }))
            .child(div().flex_none().h(px(20.)).flex().items_center()
                .child(svg().path(glyph).size(px(16.)).text_color(rgb(ink))))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.))
                .child(div().flex().flex_wrap().items_center().gap_x(px(10.)).line_height(px(20.))
                    .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(name.clone()))
                    .when(noted, |d| d.child(div().text_size(px(13.)).text_color(rgb(ink)).child(state)))
                    .when(skill.manual, |d| {
                        d.child(div().text_size(px(13.)).text_color(rgb(p.faint)).child("Uso manual"))
                    }))
                .child(div().text_size(px(13.)).line_height(px(19.)).text_color(rgb(p.muted))
                    .when(!expanded, |d| d.truncate()).child(description)));
        div().flex().items_center().gap(px(4.)).pr(px(10.)).rounded(px(8.))
            .when(expanded, |d| d.bg(wash(p.text, 0.04)))
            .hover(|d| d.bg(wash(palette().text, 0.06)))
            .child(summary)
            .child(div().flex_none().child(buttons))
    }

    fn skill_group(&self, group: Group, cx: &Context<Self>) -> Option<Div> {
        let p = palette();
        let skills: Vec<&Skill> = self.skills.survey.iter().flat_map(|survey| &survey.skills)
            .filter(|skill| Group::of(skill) == group).collect();
        if skills.is_empty() {
            return None;
        }
        // Updating also completes what Claude Code is missing.
        let pending = names(skills.iter().copied().filter(|skill| match group {
            Group::Attention => skill.status == Status::Outdated || skill.partial(),
            Group::Installed => false,
            Group::Available => true,
        }));
        let idle = !self.skills.checking && self.skills.busy.is_none();
        let bulk = (pending.len() > 1).then(|| {
            // Some skills in need of attention have nothing to update, so say how many do.
            let update = format!("Atualizar todas ({})", pending.len());
            let run = cx.listener(move |v, _: &ClickEvent, _, cx| v.change_skills(Change::Install, pending.clone(), cx));
            let button = if group == Group::Attention {
                primary_action("skills-update-all", update, run)
            } else {
                action("skills-install-all", "Instalar todas", run)
            };
            button.when(!idle, |b| b.opacity(0.5).cursor_default())
        });
        Some(div().flex().flex_col().gap(px(2.))
            .child(div().flex().items_center().gap(px(7.)).min_h(px(30.)).text_size(px(13.))
                .child(div().font_weight(FontWeight::MEDIUM).text_color(rgb(p.muted)).child(group.label()))
                .child(div().flex_1().text_color(rgb(p.faint)).child(skills.len().to_string()))
                .children(bulk))
            // Rows reach past the text edge, so their content lines up with the titles.
            .child(div().flex().flex_col().gap(px(2.)).mx(px(-10.))
                .children(skills.into_iter().map(|skill| self.skill_row(skill, cx)))))
    }

    pub(super) fn skills_section(&self, cx: &Context<Self>) -> Div {
        let p = palette();
        let page = &self.skills;
        let problem = page.error.clone().or_else(|| {
            let survey = page.survey.as_ref()?;
            survey.problem.as_ref().map(|problem| format!("Catálogo não verificado. {problem}"))
        });
        let attention = page.survey.iter().flat_map(|survey| &survey.skills)
            .filter(|skill| Group::of(skill) == Group::Attention).count();
        let (summary, ink): (SharedString, u32) = if page.checking {
            ("Consultando o GitHub…".into(), p.muted)
        } else if page.survey.is_none() || problem.is_some() {
            ("Não verificado".into(), p.muted)
        } else if attention > 0 {
            (count(attention, "skill precisa de atenção", "skills precisam de atenção").into(), p.warning)
        } else {
            ("Tudo em dia".into(), p.git_added)
        };
        let idle = !page.checking && page.busy.is_none();
        section("Skills do Phoenix", "Instruções prontas para agentes. Valem para todos os projetos, no Claude Code e nos agentes que leem a pasta .agents, como Codex, OpenCode e Oh My Pi.")
            .child(div().flex().items_center().gap(px(4.))
                .child(div().id("skills-summary").role(Role::Status).aria_label(summary.clone())
                    .flex_1().min_w_0().text_size(px(13.)).text_color(rgb(ink)).child(summary))
                .child(tool("skills-check", "Verificar agora", "icons/refresh-cw.svg", p.text)
                    .when(!idle, |b| b.opacity(0.5).cursor_default())
                    .on_click(cx.listener(|v, _, _, cx| v.check_skills(cx))))
                .child(tool("skills-repository", "Ver no GitHub", "icons/external-link.svg", p.text)
                    .on_click(|_, _, cx| cx.open_url(REPOSITORY))))
            .children(problem.map(dialog::error))
            .child(div().flex().flex_col().gap(px(18.)).children(
                [Group::Attention, Group::Installed, Group::Available].into_iter()
                    .filter_map(|group| self.skill_group(group, cx))))
            .child(div().pt(px(8.)).text_size(px(13.)).line_height(px(19.)).text_color(rgb(p.faint))
                .child("Instalar, atualizar e remover usa a CLI skills pelo npx e requer o Node.js. Sessões de agentes já abertas podem precisar ser reiniciadas."))
    }
}
