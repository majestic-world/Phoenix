//! The Tasks panel in the inspector: every task the open folder's build files offer, plus
//! the configurations the user saved, each one run, stopped, edited or saved from its row.
use super::{Detected, RunConfig, RunConfigs, RunState, RunTool, state_icon};
use crate::{
    Phoenix,
    chat::process::command_output,
    chrome::tool_button,
    file_icons::{self, FilePlace},
    theme::palette,
    workspace::{Entry, menu_entry, wash},
};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Icon, IconName,
    menu::{ContextMenuExt, PopupMenu},
    scroll::ScrollableElement,
    tooltip::Tooltip,
};
use std::{
    collections::HashSet,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

const SAVED: &str = "saved";
const ROW: f32 = 28.;

/// What the panel shows for the open folder.
#[derive(Default)]
pub(crate) struct TaskPanel {
    folder: PathBuf,
    /// `None` until the build files are first read.
    detected: Option<Detected>,
    gradle: GradleTasks,
    /// Groups whose open state differs from their default, by key.
    toggled: HashSet<String>,
    selected: Option<String>,
    scroll: UniformListScrollHandle,
    read: Option<Task<()>>,
}

/// Listing Gradle's tasks runs the build scripts, so only the user starts it.
#[derive(Default)]
enum GradleTasks {
    #[default]
    Unread,
    Reading(#[allow(dead_code)] Task<()>),
    Ready(Vec<(String, Vec<String>)>),
    Failed(SharedString),
}

#[derive(Clone, Copy)]
enum GroupKind {
    Saved,
    Tool(RunTool),
    Folder,
}

#[derive(Clone)]
enum Row {
    Group { key: String, title: SharedString, kind: GroupKind, depth: usize, open: bool },
    Task { key: String, config: RunConfig, saved: bool, title: SharedString, depth: usize },
    Note { text: SharedString, depth: usize },
    LoadGradle { retry: bool },
}

/// PowerShell runs the line, so a name taken from a build file must stay one argument.
pub(crate) fn argument(name: &str) -> String {
    let plain = name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/' | '+'));
    if plain { name.to_owned() } else { format!("'{}'", name.replace('\'', "''")) }
}

/// The groups of `gradle tasks --all`, each a title underlined with dashes and ending in
/// "tasks", then one `name - description` per line.
fn gradle_groups(text: &str) -> Vec<(String, Vec<String>)> {
    let underline = |line: &str| !line.is_empty() && line.bytes().all(|b| b == b'-');
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut inside = false;
    let mut lines = text.lines().map(str::trim_end).peekable();
    while let Some(line) = lines.next() {
        if lines.peek().is_some_and(|next| underline(next)) {
            lines.next();
            let title = line.strip_suffix(" tasks");
            inside = title.is_some();
            if let Some(title) = title {
                groups.push((title.to_lowercase(), Vec::new()));
            }
        } else if line.is_empty() {
            inside = false;
        } else if inside && let Some((_, tasks)) = groups.last_mut() {
            let name = line.split(" - ").next().unwrap_or(line).trim();
            if !name.contains(char::is_whitespace) {
                tasks.push(name.to_owned());
            }
        }
    }
    groups.retain(|(_, tasks)| !tasks.is_empty());
    groups
}

fn read_gradle(dir: &Path) -> Result<Vec<(String, Vec<String>)>, String> {
    let wrapper = dir.join("gradlew.bat");
    let program = if wrapper.is_file() { wrapper } else { PathBuf::from("gradle.bat") };
    let output = command_output(
        Command::new(program)
            .args(["-q", "tasks", "--all", "--console=plain"])
            .current_dir(dir)
            .creation_flags(0x08000000),
    )
    .map_err(|error| format!("Não foi possível iniciar o Gradle: {error}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        let reason = error.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with("FAILURE"));
        return Err(format!("O Gradle falhou: {}", reason.unwrap_or("sem detalhes")));
    }
    Ok(gradle_groups(&String::from_utf8_lossy(&output.stdout)))
}

impl TaskPanel {
    fn group(&self, rows: &mut Vec<Row>, key: String, title: impl Into<SharedString>, kind: GroupKind, default: bool) -> bool {
        let open = default != self.toggled.contains(&key);
        let depth = usize::from(matches!(kind, GroupKind::Folder));
        rows.push(Row::Group { key, title: title.into(), kind, depth, open });
        open
    }

    fn rows(&self, configs: Option<&RunConfigs>) -> Vec<Row> {
        let mut rows = Vec::new();
        let saved = configs.map_or(&[][..], |configs| &configs.items);
        if self.group(&mut rows, SAVED.into(), "Configurações salvas", GroupKind::Saved, true) {
            if saved.is_empty() {
                rows.push(Row::Note { text: "Nenhuma. Use + para adicionar.".into(), depth: 1 });
            }
            rows.extend(saved.iter().map(|config| Row::Task {
                key: format!("{SAVED}/{}", config.name),
                title: config.name.clone().into(),
                config: config.clone(),
                saved: true,
                depth: 1,
            }));
        }
        let Some(detected) = &self.detected else { return rows };
        for &tool in &detected.tools {
            let key = tool.title().to_owned();
            if !self.group(&mut rows, key.clone(), tool.title(), GroupKind::Tool(tool), true) {
                continue;
            }
            let task = |name: &str, depth: usize| {
                // The tasks every project of a tool offers may carry options of their own.
                let literal = tool.common().contains(&name);
                let mut config = RunConfig {
                    name: String::new(),
                    tool,
                    task: if literal { name.to_owned() } else { argument(name) },
                    file: None,
                };
                config.name = config.command_line(|_| false);
                Row::Task { key: format!("{key}/{name}"), config, saved: false, title: name.to_owned().into(), depth }
            };
            if tool == RunTool::Gradle && let GradleTasks::Ready(groups) = &self.gradle {
                for (title, tasks) in groups {
                    // A large build lists hundreds of tasks; its groups start closed, except the main one.
                    if self.group(&mut rows, format!("{key}/{title}/"), title.clone(), GroupKind::Folder, title == "build") {
                        rows.extend(tasks.iter().map(|name| task(name, 2)));
                    }
                }
                continue;
            }
            let tasks = detected.tasks(tool);
            if tasks.is_empty() {
                rows.push(Row::Note { text: "Nenhuma tarefa encontrada.".into(), depth: 1 });
            }
            rows.extend(tasks.iter().map(|name| task(name, 1)));
            if tool == RunTool::Gradle {
                match &self.gradle {
                    GradleTasks::Reading(_) => {
                        rows.push(Row::Note { text: "Lendo as tarefas do Gradle…".into(), depth: 1 });
                    }
                    GradleTasks::Failed(reason) => {
                        rows.push(Row::Note { text: reason.clone(), depth: 1 });
                        rows.push(Row::LoadGradle { retry: true });
                    }
                    GradleTasks::Unread | GradleTasks::Ready(_) => rows.push(Row::LoadGradle { retry: false }),
                }
            }
        }
        if detected.tools.is_empty() {
            rows.push(Row::Note { text: "Nenhum arquivo de build nesta pasta.".into(), depth: 0 });
        }
        rows
    }
}

impl Phoenix {
    /// Read the open folder's build files when the panel first shows it.
    pub(crate) fn sync_tasks(&mut self, cx: &mut Context<Self>) {
        if self.tasks.folder != self.directory {
            self.tasks.detected = None;
            self.tasks.gradle = GradleTasks::Unread;
            self.tasks.selected = None;
            self.tasks.folder = self.directory.clone();
            self.read_tasks(cx);
        }
    }

    /// Files changed: read the build files again if the panel is in use.
    pub(crate) fn refresh_tasks(&mut self, cx: &mut Context<Self>) {
        if self.prefs.inspector_mode == crate::InspectorMode::Tasks && self.tasks.folder == self.directory {
            self.read_tasks(cx);
        }
    }

    fn read_tasks(&mut self, cx: &mut Context<Self>) {
        let dir = self.tasks.folder.clone();
        let read = cx.background_spawn(async move { Detected::read(&dir) });
        self.tasks.read = Some(cx.spawn(async move |this, cx| {
            let detected = read.await;
            let _ = this.update(cx, |v, cx| {
                if v.tasks.detected.as_ref() != Some(&detected) {
                    v.tasks.detected = Some(detected);
                    cx.notify();
                }
            });
        }));
    }

    fn load_gradle_tasks(&mut self, cx: &mut Context<Self>) {
        let dir = self.tasks.folder.clone();
        let read = cx.background_spawn(async move { read_gradle(&dir) });
        // A change of folder drops this task, and its result with it.
        self.tasks.gradle = GradleTasks::Reading(cx.spawn(async move |this, cx| {
            let result = read.await;
            let _ = this.update(cx, |v, cx| {
                v.tasks.gradle = match result {
                    Ok(groups) => GradleTasks::Ready(groups),
                    Err(reason) => GradleTasks::Failed(reason.into()),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(crate) fn tasks_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let project = self.project_of(&self.directory);
        let rows = self.tasks.rows(self.prefs.run_configs.get(&project));
        let count = rows.len();
        let list = uniform_list(
            "task-rows",
            count,
            cx.processor(move |v, range: std::ops::Range<usize>, w, cx| {
                let scale = w.scale_factor();
                range.filter_map(|ix| rows.get(ix).map(|row| v.task_row(ix, row, scale, cx))).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.tasks.scroll)
        .size_full();
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .text_color(rgb(palette().text))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .pl(px(14.))
                    .pr(px(10.))
                    .pt(px(10.))
                    .pb(px(8.))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child("Tarefas"))
                    .child(
                        tool_button("tasks-add", "Nova configuração", "icons/plus.svg", false)
                            .on_click(cx.listener(|v, _, w, cx| v.edit_run_config(None, false, w, cx))),
                    )
                    .child(
                        tool_button("tasks-refresh", "Atualizar tarefas", "icons/refresh-cw.svg", false)
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.read_tasks(cx);
                                // Only a list the user asked for is worth running Gradle again.
                                if matches!(v.tasks.gradle, GradleTasks::Ready(_)) {
                                    v.load_gradle_tasks(cx);
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .px(px(6.))
                    .pb(px(6.))
                    .child(list)
                    .vertical_scrollbar(&self.tasks.scroll),
            )
    }

    fn task_row(&self, ix: usize, row: &Row, scale: f32, cx: &Context<Self>) -> AnyElement {
        let p = palette();
        let depth = match row {
            Row::Group { depth, .. } | Row::Task { depth, .. } | Row::Note { depth, .. } => *depth,
            Row::LoadGradle { .. } => 1,
        };
        let line = || div().h(px(ROW)).w_full().min_w_0().flex().items_center().gap(px(6.))
            .pl(px(6. + depth as f32 * 14.)).pr(px(12.)).rounded(px(6.));
        let clickable = |label: SharedString| {
            line().id(("task-row", ix)).role(Role::Button).aria_label(label).tab_index(0).cursor_pointer()
                .focus_visible(|d| d.bg(rgb(palette().focus)))
        };
        let glyph = |path: &'static str, color: u32| svg().path(path).size(px(15.)).flex_none().text_color(rgb(color));
        let tool_icon = |tool: RunTool| {
            file_icons::file(tool.sample(), FilePlace::Tree { selected: false, ignored: false }, scale, cx)
        };
        // Tasks align with the text of a group at their depth, past its chevron.
        let chevron = || div().flex_none().w(px(12.)).flex().items_center().text_color(rgb(p.muted));
        match row {
            Row::Note { text, .. } => {
                let full = text.clone();
                line().id(("task-note", ix)).text_color(rgb(p.faint)).child(chevron())
                    .child(div().flex_1().min_w_0().truncate().child(text.clone()))
                    .tooltip(move |w, cx| Tooltip::new(full.clone()).build(w, cx))
                    .into_any_element()
            }
            Row::LoadGradle { retry } => {
                let label = if *retry { "Tentar novamente" } else { "Carregar todas as tarefas" };
                clickable(label.into()).text_color(rgb(p.accent)).hover(|d| d.bg(rgb(palette().raised)))
                    .child(chevron()).child(glyph("icons/refresh-cw.svg", p.accent)).child(label)
                    .tooltip(|w, cx| Tooltip::new("Executa o Gradle do projeto para listar as tarefas").build(w, cx))
                    .on_click(cx.listener(|v, _, _, cx| v.load_gradle_tasks(cx)))
                    .into_any_element()
            }
            Row::Group { key, title, kind, open, .. } => {
                let key = key.clone();
                clickable(title.clone()).aria_expanded(*open).hover(|d| d.bg(rgb(palette().raised)))
                    .child(chevron().child(
                        Icon::new(if *open { IconName::ChevronDown } else { IconName::ChevronRight }).size(px(11.)),
                    ))
                    .child(match kind {
                        GroupKind::Saved => glyph("icons/bookmark.svg", p.ansi[3]).into_any_element(),
                        GroupKind::Tool(tool) => tool_icon(*tool),
                        GroupKind::Folder => file_icons::folder(Path::new(title.as_ref()), *open, false, scale, cx),
                    })
                    .child(div().flex_1().min_w_0().truncate()
                        .when(!matches!(kind, GroupKind::Folder), |d| d.font_weight(FontWeight::MEDIUM))
                        .child(title.clone()))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if !v.tasks.toggled.remove(&key) {
                            v.tasks.toggled.insert(key.clone());
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            }
            Row::Task { key, config, saved, title, .. } => {
                let saved = *saved;
                let run = self.current_run().filter(|run| run.name == config.name);
                let state = run.map(|run| run.state);
                let busy = state.is_some_and(RunState::busy);
                let selected = self.tasks.selected.as_ref() == Some(key);
                let tip: SharedString = format!("{} · clique duas vezes para executar", config.summary()).into();
                let action = |id: &'static str, label: String, path: &'static str, color: u32| {
                    let tip: SharedString = label.clone().into();
                    div().id((id, ix)).role(Role::Button).aria_label(label).size(px(22.)).flex_none()
                        .flex().items_center().justify_center().rounded(px(5.)).cursor_pointer()
                        .hover(|d| d.bg(wash(palette().text, 0.1)))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                        .child(svg().path(path).size(px(14.)).flex_none().text_color(rgb(color)))
                        // Rows stay quiet until pointed at, selected or running. Transparent, not
                        // invisible: assistive tools can still press what they list.
                        .when(!selected && !busy, |d| d.opacity(0.).group_hover("task-row", |d| d.opacity(1.)))
                };
                let start = {
                    let config = config.clone();
                    move |v: &mut Self, w: &mut Window, cx: &mut Context<Self>| v.run_task(config.clone(), saved, w, cx)
                };
                let (pick, launch) = (key.clone(), start.clone());
                clickable(title.clone())
                    .group("task-row")
                    .aria_selected(selected)
                    .when(selected, |d| d.bg(rgb(p.accent_soft)))
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(palette().raised))))
                    .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    .on_click(cx.listener(move |v, event: &ClickEvent, w, cx| {
                        v.tasks.selected = Some(pick.clone());
                        // Running takes a second click: a single one could start a deploy by accident.
                        if event.is_keyboard() || event.click_count() == 2 {
                            launch(v, w, cx);
                        }
                        cx.notify();
                    }))
                    .child(chevron())
                    .child(match state {
                        // A running task keeps its gear, in green. The icons of saved ones have
                        // fixed colors, so those show the green play instead.
                        _ if busy && !saved => glyph("icons/settings.svg", p.git_added).into_any_element(),
                        Some(RunState::Starting | RunState::Running | RunState::Failed(_)) => state_icon(state).into_any_element(),
                        // Saved ones mix tools, so each shows its own.
                        _ if saved => tool_icon(config.tool),
                        _ => glyph("icons/settings.svg", config.tool.tint()).into_any_element(),
                    })
                    .child(div().flex_1().min_w_0().truncate().when(busy, |d| d.text_color(rgb(p.git_added))).child(title.clone()))
                    .when(saved, |d| {
                        let config = config.clone();
                        d.child(action("task-edit", format!("Editar {title}"), "icons/pencil.svg", p.muted).on_click(
                            cx.listener(move |v, _, w, cx| {
                                cx.stop_propagation();
                                v.edit_run_config(Some(config.clone()), true, w, cx);
                            }),
                        ))
                    })
                    .child(if busy {
                        action("task-stop", format!("Parar {title}"), "icons/square.svg", p.git_deleted).on_click(
                            cx.listener(|v, _, w, cx| {
                                cx.stop_propagation();
                                v.stop_run(w, cx);
                            }),
                        )
                    } else {
                        let start = start.clone();
                        action("task-run", format!("Executar {title}"), "icons/play.svg", p.git_added).on_click(
                            cx.listener(move |v, _, w, cx| {
                                cx.stop_propagation();
                                start(v, w, cx);
                            }),
                        )
                    })
                    .context_menu({
                        let (this, config, output) = (cx.weak_entity(), config.clone(), state.is_some());
                        move |menu: PopupMenu, _, _| {
                            let item = |label: &'static str,
                                        glyph: &'static str,
                                        entry: Entry,
                                        act: fn(&mut Phoenix, RunConfig, bool, &mut Window, &mut Context<Phoenix>)| {
                                let (this, config) = (this.clone(), config.clone());
                                menu_entry(label, glyph, entry).on_click(move |_, w, cx| {
                                    let _ = this.update(cx, |v, cx| act(v, config.clone(), saved, w, cx));
                                })
                            };
                            let ready = |enabled: bool| if enabled { Entry::Normal } else { Entry::Disabled };
                            let run = if busy { ("Reiniciar", "icons/rotate-cw.svg") } else { ("Executar", "icons/play.svg") };
                            let menu = menu.min_w(px(220.))
                                .item(item(run.0, run.1, Entry::Normal, Phoenix::run_task))
                                .item(item("Parar", "icons/square.svg", ready(busy), |v, _, _, w, cx| v.stop_run(w, cx)))
                                .item(item("Ver saída", "icons/square-terminal.svg", ready(output), |v, _, _, w, cx| {
                                    v.show_run_output(w, cx)
                                }))
                                .separator();
                            if saved {
                                menu.item(item("Editar configuração…", "icons/pencil.svg", Entry::Normal, |v, config, _, w, cx| {
                                    v.edit_run_config(Some(config), true, w, cx)
                                }))
                                .item(item("Remover configuração", "icons/trash.svg", Entry::Danger, |v, config, _, w, cx| {
                                    v.remove_run_config(config.name, w, cx)
                                }))
                            } else {
                                menu.item(item("Salvar como configuração…", "icons/plus.svg", Entry::Normal, |v, config, _, w, cx| {
                                    v.edit_run_config(Some(config), false, w, cx)
                                }))
                            }
                        }
                    })
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Detected, GradleTasks, Row, RunConfigs, RunTool, TaskPanel, argument, gradle_groups};

    const GRADLE: &str = "\n------------------------------------------------------------\nTasks runnable from root project 'output'\n------------------------------------------------------------\n\nBuild tasks\n-----------\nassemble - Assembles the outputs.\ncg-all:jar\n\nBuild Setup tasks\n-----------------\ninit - Initializes a new build.\n\nRules\n-----\nPattern: clean<TaskName>: Cleans the output files of a task.\n\nTo see more detail, run gradle help --task <task>\n";

    fn titles(rows: &[Row]) -> Vec<String> {
        rows.iter().filter_map(|row| match row {
            Row::Group { title, .. } => Some(format!("[{title}]")),
            Row::Task { title, .. } => Some(title.to_string()),
            _ => None,
        }).collect()
    }

    #[test]
    fn gradle_report_becomes_groups_without_rules_or_prose() {
        assert_eq!(gradle_groups(GRADLE), [
            ("build".to_owned(), vec!["assemble".to_owned(), "cg-all:jar".to_owned()]),
            ("build setup".to_owned(), vec!["init".to_owned()]),
        ]);
    }

    #[test]
    fn names_from_build_files_stay_one_powershell_argument() {
        assert_eq!(argument("build:web"), "build:web");
        assert_eq!(argument("a; rm 'b'"), "'a; rm ''b'''");
        assert_eq!(argument("@x"), "'@x'");
    }

    #[test]
    fn every_build_file_is_listed_and_groups_collapse() {
        let mut panel = TaskPanel {
            detected: Some(Detected {
                tools: vec![RunTool::Make, RunTool::Gradle],
                make: vec!["run".into()],
                ..Detected::default()
            }),
            gradle: GradleTasks::Ready(gradle_groups(GRADLE)),
            ..TaskPanel::default()
        };
        let rows = panel.rows(Some(&RunConfigs::default()));
        assert_eq!(titles(&rows), [
            "[Configurações salvas]", "[Make]", "run", "[Gradle]", "[build]", "assemble", "cg-all:jar", "[build setup]",
        ]);
        let Some(Row::Task { config, .. }) = rows.iter().find(|row| matches!(row, Row::Task { .. })) else { panic!() };
        assert_eq!(config.name, "make run");
        panel.toggled.insert("Make".into());
        assert!(!titles(&panel.rows(None)).contains(&"run".to_owned()));
    }
}
