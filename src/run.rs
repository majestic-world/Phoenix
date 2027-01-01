//! Run configurations, like an IDE's Run button: per project, a tool (Make, Cargo, npm,
//! Gradle…) and its task. F1 or the run button runs the active one in a hidden
//! PowerShell whose terminal opens as a tab of its own without taking focus. Running
//! again stops the last run first, with the whole process tree it started. What ran last
//! is what F1 and the button run next.
mod makefile;
mod tasks;

pub(crate) use makefile::make_rules;
pub(crate) use tasks::TaskPanel;
use crate::{
    Phoenix, Session,
    chat::process::Job,
    dialog::{self, Tone},
    modal, shell,
    tabs::Tab,
    theme::palette,
    workspace::{Entry, menu_entry},
};
use gpui::{prelude::*, *};
use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::component::{
    IndexPath,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
    menu::{ContextMenuExt, PopupMenu},
    searchable_list::SearchableVec,
    select::{Select, SelectEvent, SelectState},
    tooltip::Tooltip,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};

/// The tool name of a run's terminal tab.
pub(crate) const TAB: &str = "Executar";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunTool {
    Make,
    Cargo,
    Npm,
    Gradle,
    Maven,
    Ant,
    /// Any PowerShell command line.
    Command,
}

impl RunTool {
    const ALL: [Self; 7] = [Self::Make, Self::Cargo, Self::Npm, Self::Gradle, Self::Maven, Self::Ant, Self::Command];

    fn title(self) -> &'static str {
        match self {
            Self::Make => "Make",
            Self::Cargo => "Cargo",
            Self::Npm => "npm",
            Self::Gradle => "Gradle",
            Self::Maven => "Maven",
            Self::Ant => "Ant",
            Self::Command => "Comando do PowerShell",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Make => "Alvo, ex.: run (vazio usa o padrão)",
            Self::Cargo => "Ex.: run --release",
            Self::Npm => "Script, ex.: dev",
            Self::Gradle => "Tarefa, ex.: run",
            Self::Maven => "Objetivo, ex.: package",
            Self::Ant => "Alvo (vazio usa o padrão)",
            Self::Command => "Ex.: make run",
        }
    }

    /// A file of this tool, whose icon stands for it.
    fn sample(self) -> &'static Path {
        Path::new(match self {
            Self::Make => "Makefile",
            Self::Cargo => "main.rs",
            Self::Npm => "package.json",
            Self::Gradle => "build.gradle",
            Self::Maven => "pom.xml",
            Self::Ant => "build.xml",
            Self::Command => "comando.ps1",
        })
    }

    /// The color of its tasks, from the theme's terminal colors. Red stays for failures.
    fn tint(self) -> u32 {
        let index = match self {
            Self::Make => 3,
            Self::Cargo => 11,
            Self::Npm => 2,
            Self::Gradle => 6,
            Self::Maven => 5,
            Self::Ant => 12,
            Self::Command => 4,
        };
        palette().ansi[index]
    }

    /// Make and Ant fall back to the default target; the others need a task.
    fn needs_task(self) -> bool {
        !matches!(self, Self::Make | Self::Ant)
    }

    /// Tasks every project of this tool offers.
    fn common(self) -> &'static [&'static str] {
        match self {
            Self::Cargo => &["run", "build", "test", "run --release"],
            Self::Gradle => &["run", "build", "test", "bootRun"],
            Self::Maven => &["package", "test", "install", "spring-boot:run"],
            _ => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunConfig {
    pub name: String,
    pub tool: RunTool,
    #[serde(default)]
    pub task: String,
    /// The Makefile a Make target came from, relative to the open folder; `None` lets
    /// Make choose the folder's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
}

impl RunConfig {
    /// The command it runs, for people to read.
    fn summary(&self) -> String {
        let line = self.command_line(|_| false);
        match &self.file {
            Some(file) => format!("{line} ({})", file.display()),
            None => line,
        }
    }

    /// What the run button shows: the task alone, unless the user named it.
    fn short_name(&self) -> String {
        let task = self.task.trim();
        let unnamed = self.tool != RunTool::Command
            && !task.is_empty()
            && [false, true].into_iter().any(|wrapper| self.name == self.command_line(|_| wrapper));
        if !unnamed {
            return self.name.clone();
        }
        // Names from build files may be quoted for PowerShell.
        match task.strip_prefix('\'').and_then(|task| task.strip_suffix('\'')) {
            Some(quoted) => quoted.replace("''", "'"),
            None => task.to_owned(),
        }
    }

    fn same_command(&self, other: &Self) -> bool {
        (self.tool, self.task.trim(), &self.file) == (other.tool, other.task.trim(), &other.file)
    }

    /// The PowerShell line that runs it; `has` tells which files the folder holds, so a
    /// Gradle or Maven wrapper wins over a global install.
    fn command_line(&self, has: impl Fn(&str) -> bool) -> String {
        let task = self.task.trim();
        let wrapper = |file: &str, global: &str| {
            if has(file) { format!(".\\{file}") } else { global.to_owned() }
        };
        let program = match self.tool {
            RunTool::Command => return task.to_owned(),
            RunTool::Make => "make".to_owned(),
            RunTool::Cargo => "cargo".to_owned(),
            RunTool::Npm => "npm run".to_owned(),
            RunTool::Gradle => wrapper("gradlew.bat", "gradle"),
            RunTool::Maven => wrapper("mvnw.cmd", "mvn"),
            RunTool::Ant => "ant".to_owned(),
        };
        if task.is_empty() { program } else { format!("{program} {task}") }
    }
}

/// A project's run configurations and what F1 runs: what ran last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunConfigs {
    /// The configuration F1 runs while `last` is empty.
    pub active: Option<String>,
    pub items: Vec<RunConfig>,
    /// A task run straight from a build file, without a saved configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<RunConfig>,
}

impl RunConfigs {
    fn active(&self) -> Option<&RunConfig> {
        self.active
            .as_ref()
            .and_then(|name| self.items.iter().find(|c| &c.name == name))
            .or(self.items.first())
    }

    /// What F1 and the run button run, and whether it is a saved configuration.
    fn target(&self) -> Option<(&RunConfig, bool)> {
        self.last.as_ref().map(|config| (config, false)).or_else(|| self.active().map(|config| (config, true)))
    }

    fn ran(&mut self, config: &RunConfig, saved: bool) {
        if saved {
            self.active = Some(config.name.clone());
            self.last = None;
        } else {
            self.last = Some(config.clone());
        }
    }

    /// Add `config`, or replace the one named `editing`. F1 keeps running what it ran,
    /// under its new name if that is what changed. Names are unique in any letter case.
    fn save(&mut self, editing: Option<&str>, config: RunConfig) -> Result<(), &'static str> {
        let key = config.name.to_lowercase();
        if self.items.iter().any(|c| Some(c.name.as_str()) != editing && c.name.to_lowercase() == key) {
            return Err("Já existe uma configuração com esse nome.");
        }
        let first = self.target().is_none();
        let renamed = editing.is_some() && self.active.as_deref() == editing;
        let promoted = editing.is_none() && self.last.as_ref().is_some_and(|last| last.same_command(&config));
        if first || renamed || promoted {
            self.active = Some(config.name.clone());
        }
        if promoted {
            self.last = None;
        }
        match editing.and_then(|old| self.items.iter_mut().find(|c| c.name == old)) {
            Some(slot) => *slot = config,
            None => self.items.push(config),
        }
        Ok(())
    }

    fn remove(&mut self, name: &str) {
        self.items.retain(|c| c.name != name);
        if self.active.as_deref() == Some(name) {
            self.active = self.items.first().map(|c| c.name.clone());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RunState {
    /// Building or starting: no window yet.
    Starting,
    /// A window of the run is up, or the command keeps running after showing one.
    Running,
    Finished,
    Failed(u32),
    Stopped,
}

/// The last run in a folder: its terminal tab and how it is going.
pub(crate) struct Run {
    tab: u64,
    name: String,
    state: RunState,
    _monitor: Task<()>,
}

impl RunState {
    fn busy(self) -> bool {
        matches!(self, Self::Starting | Self::Running)
    }
}

/// What a folder offers to run: the tools its build files suggest, the likeliest first,
/// and their tasks.
#[derive(Default, PartialEq)]
struct Detected {
    tools: Vec<RunTool>,
    make: Vec<String>,
    npm: Vec<String>,
    ant: Vec<String>,
    gradle_wrapper: bool,
    maven_wrapper: bool,
}

impl Detected {
    fn read(dir: &Path) -> Self {
        let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
        let exists = |name: &str| dir.join(name).is_file();
        let makefile = ["Makefile", "makefile", "GNUmakefile"].into_iter().find_map(read);
        let package = read("package.json");
        let build_xml = read("build.xml");
        let gradle = ["gradlew.bat", "build.gradle", "build.gradle.kts"].into_iter().any(exists);
        let maven = exists("pom.xml");
        let tools = [
            (RunTool::Make, makefile.is_some()),
            (RunTool::Cargo, exists("Cargo.toml")),
            (RunTool::Npm, package.is_some()),
            (RunTool::Gradle, gradle),
            (RunTool::Maven, maven),
            (RunTool::Ant, build_xml.is_some()),
        ];
        Self {
            tools: tools.into_iter().filter(|&(_, found)| found).map(|(tool, _)| tool).collect(),
            make: makefile.as_deref().map(make_targets).unwrap_or_default(),
            npm: package.as_deref().map(npm_scripts).unwrap_or_default(),
            ant: build_xml.as_deref().map(ant_targets).unwrap_or_default(),
            gradle_wrapper: exists("gradlew.bat"),
            maven_wrapper: exists("mvnw.cmd"),
        }
    }

    fn has(&self, file: &str) -> bool {
        match file {
            "gradlew.bat" => self.gradle_wrapper,
            "mvnw.cmd" => self.maven_wrapper,
            _ => false,
        }
    }

    fn tasks(&self, tool: RunTool) -> Vec<String> {
        match tool {
            RunTool::Make => self.make.clone(),
            RunTool::Npm => self.npm.clone(),
            RunTool::Ant => self.ant.clone(),
            other => other.common().iter().map(|&t| t.to_owned()).collect(),
        }
    }
}

/// The task selector offers each name once, in order of first appearance.
fn make_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for (_, names) in make_rules(text) {
        for name in names {
            if !targets.contains(&name) {
                targets.push(name);
            }
        }
    }
    targets
}

/// Keep both the file and the goal out of PowerShell. `--` also ends Make's
/// option parsing; `-f` takes the file name relative to the working directory.
fn make_invocation<'a>(path: &'a Path, target: &'a str) -> Option<(&'a Path, [&'a OsStr; 4])> {
    if !makefile::literal_target(target) {
        return None;
    }
    Some((path.parent()?, [OsStr::new("-f"), path.file_name()?, OsStr::new("--"), OsStr::new(target)]))
}

fn npm_scripts(text: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|package| package.get("scripts")?.as_object().map(|s| s.keys().cloned().collect()))
        .unwrap_or_default()
}

fn ant_targets(text: &str) -> Vec<String> {
    text.match_indices("<target")
        .filter_map(|(at, _)| {
            let tag = &text[at..];
            let tag = &tag[..tag.find('>')?];
            let name = &tag[tag.find("name=\"")? + 6..];
            Some(name[..name.find('"')?].to_owned())
        })
        .collect()
}

/// A turning ring while a run is up, then play again, red after a failure.
///
/// The ring turns in the scene already painted: GPUI moves the sprite and presents it
/// again without rendering, laying out or painting any view. A GIF or `with_animation`
/// would render the view that holds it on every step instead, and its open document or
/// chat with it. See [`Phoenix::allow_run_motion`] for when Windows turns animations off.
fn state_icon(state: Option<RunState>) -> Svg {
    let p = palette();
    let glyph = |path: &'static str, color: u32| svg().path(path).size(px(15.)).flex_none().text_color(rgb(color));
    let ring = |color: u32| {
        glyph("icons/loader-circle.svg", color).with_timed_transformation(
            TimedTransformation::rotation(Duration::from_millis(900), Transformation::default()).with_max_fps(24.),
        )
    };
    match state {
        Some(RunState::Starting) => ring(p.accent),
        Some(RunState::Running) => ring(p.git_added),
        Some(RunState::Failed(_)) => glyph("icons/play.svg", p.git_deleted),
        _ => glyph("icons/play.svg", p.faint),
    }
}

impl Phoenix {
    /// A run lives in the first pane of its tab, which shares the tab's id.
    fn run_tab_open(&self, tab: u64) -> bool {
        self.find_pane(tab).is_some()
    }

    fn run_session(&self, tab: u64) -> Option<&Session> {
        self.find_pane(tab).map(|pane| &pane.session)
    }

    /// The open folder's last run, while its tab is open.
    fn current_run(&self) -> Option<&Run> {
        self.runs.get(&self.directory).filter(|run| self.run_tab_open(run.tab))
    }

    /// The ring is how a run shows that it is alive, so it turns even with the animation
    /// effects of Windows off, which would freeze it. GPUI has one switch for every
    /// animation; the user's choice is back as soon as nothing runs.
    fn allow_run_motion(&self, cx: &mut App) {
        let busy = self.runs.values().any(|run| run.state.busy());
        let preference = if busy { ReduceMotionPreference::Allow } else { ReduceMotionPreference::System };
        set_reduce_motion_preference(preference, cx);
    }

    /// F1 and the run button: run again what ran last, stopping it first. Without anything
    /// to run, ask for a configuration.
    pub(crate) fn run_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let project = self.project_of(&self.directory);
        let Some((config, saved)) = self.prefs.run_configs.get(&project)
            .and_then(RunConfigs::target).map(|(config, saved)| (config.clone(), saved))
        else {
            return self.edit_run_config(None, false, w, cx);
        };
        self.run_task(config, saved, w, cx);
    }

    /// Run `config` and remember it for F1.
    fn run_task(&mut self, config: RunConfig, saved: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.remember_run(&config, saved);
        if let Some(file) = &config.file {
            return self.launch_make(&self.directory.join(file), &config.task, w, cx);
        }
        let Some((_, shell)) = shell::resolve(self.prefs.powershell) else {
            self.notice = "Executar: o PowerShell não foi encontrado.".into();
            return cx.notify();
        };
        let line = config.command_line(|file| self.directory.join(file).is_file());
        let args = [OsStr::new("-NoLogo"), OsStr::new("-NoProfile"), OsStr::new("-Command"), OsStr::new(&line)];
        self.launch_run(config.name.clone(), shell.as_os_str(), &args, None, w, cx);
    }

    fn remember_run(&mut self, config: &RunConfig, saved: bool) {
        let project = self.project_of(&self.directory);
        let configs = self.prefs.run_configs.entry(project).or_default();
        let before = configs.clone();
        configs.ran(config, saved);
        if *configs != before {
            self.persist();
        }
    }

    /// The editor's run buttons. A Makefile outside the open folder runs without becoming
    /// what F1 runs, which must hold in the project's other worktrees too.
    pub(crate) fn run_make_target(&mut self, path: &Path, target: &str, w: &mut Window, cx: &mut Context<Self>) {
        if let Ok(file) = path.strip_prefix(&self.directory)
            && makefile::literal_target(target)
        {
            let config = RunConfig {
                name: format!("make {target}"),
                tool: RunTool::Make,
                task: target.to_owned(),
                file: Some(file.to_owned()),
            };
            self.remember_run(&config, false);
        }
        self.launch_make(path, target, w, cx);
    }

    fn launch_make(&mut self, path: &Path, target: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some((dir, args)) = make_invocation(path, target) else {
            self.notice = "Executar: arquivo ou alvo do Make inválido.".into();
            return cx.notify();
        };
        self.launch_run(format!("make {target}"), OsStr::new("make"), &args, Some(dir), w, cx);
    }

    /// A nested Makefile changes the working directory, not the project that
    /// owns the terminal, stop action and run monitor.
    fn launch_run(
        &mut self,
        name: String,
        program: &OsStr,
        args: &[&OsStr],
        cwd: Option<&Path>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dir = self.directory.clone();
        // The last run's app may hold the files this build rewrites.
        let tab = self.runs.remove(&dir).map(|run| run.tab)
            .filter(|&id| self.tabs.iter().filter_map(Tab::as_terminal).any(|t| t.pane(id).is_some()));
        let previous = tab.and_then(|id| self.find_pane(id));
        let size = previous.map_or(self.size, |pane| pane.size);
        if let Some(pane) = previous {
            pane.session.job.stop();
        }
        if tab.is_some() && tab == self.focused_terminal {
            self.composing.cancel(w, cx);
        }
        if tab.is_some() && tab == self.terminal_drag.map(|drag| drag.pane()) {
            self.terminal_drag = None;
        }
        let session = match Session::run(program, args, cwd.unwrap_or(&dir), size, self.prefs.terminal_history) {
            Ok(session) => session,
            Err(error) => {
                self.notice = format!("Executar {name}: {error:#}");
                self.allow_run_motion(cx);
                return cx.notify();
            }
        };
        let (job, code) = (session.job.clone(), session.exit_code.clone());
        let id = tab.unwrap_or_else(|| {
            self.next += 1;
            self.next
        });
        self.watch_terminal(id, TAB, &session, false, w, cx);
        let pane = self.tabs.iter_mut().filter_map(Tab::as_terminal_mut).find_map(|t| t.pane_mut(id));
        match pane {
            // The last run's session goes with its content.
            Some(pane) => pane.replace(session, size),
            None => {
                self.tabs.push(Tab::terminal(id, TAB, session, size));
                // The run opens in the background; with no tab in view, the launcher stays.
                if self.active == 0 {
                    self.launcher_open = true;
                }
            }
        }
        let monitor = self.monitor_run(dir.clone(), id, job, code, cx);
        self.runs.insert(dir, Run { tab: id, name, state: RunState::Starting, _monitor: monitor });
        self.allow_run_motion(cx);
        self.notice.clear();
        cx.notify();
    }

    /// Follow a run until it ends: a window of its processes makes it running, its exit
    /// code finishes it.
    fn monitor_run(
        &self,
        dir: PathBuf,
        tab: u64,
        job: Arc<Job>,
        code: Arc<OnceLock<u32>>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut shown = false;
            loop {
                cx.background_executor().timer(Duration::from_millis(300)).await;
                let probe = job.clone();
                let (window, active) = cx
                    .background_spawn(async move {
                        (probe.has_visible_window().unwrap_or(false), probe.has_active_members().unwrap_or(true))
                    })
                    .await;
                shown |= window;
                let state = match code.get() {
                    Some(&failure) if failure != 0 => RunState::Failed(failure),
                    Some(_) if !active => RunState::Finished,
                    _ if shown => RunState::Running,
                    _ => RunState::Starting,
                };
                let follow = this.update(cx, |v, cx| {
                    let open = v.run_tab_open(tab);
                    let Some(run) = v.runs.get_mut(&dir).filter(|run| run.tab == tab) else { return false };
                    if !open {
                        v.runs.remove(&dir);
                        v.allow_run_motion(cx);
                        cx.notify();
                        return false;
                    }
                    if run.state == RunState::Stopped {
                        return false;
                    }
                    if run.state != state {
                        run.state = state;
                        v.allow_run_motion(cx);
                        cx.notify();
                    }
                    state.busy()
                });
                if !follow.unwrap_or(false) {
                    break;
                }
            }
        })
    }

    fn stop_run(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.current_run().map(|run| run.tab) else { return };
        if let Some(session) = self.run_session(tab) {
            session.job.stop();
        }
        if let Some(run) = self.runs.get_mut(&self.directory) {
            run.state = RunState::Stopped;
        }
        self.allow_run_motion(cx);
        cx.notify();
    }

    fn show_run_output(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.current_run().map(|run| run.tab) {
            self.activate_tab(tab, w, cx);
        }
    }

    fn choose_run_config(&mut self, name: String, cx: &mut Context<Self>) {
        let project = self.project_of(&self.directory);
        if let Some(configs) = self.prefs.run_configs.get_mut(&project) {
            configs.active = Some(name);
            configs.last = None;
            self.persist();
            cx.notify();
        }
    }

    fn remove_run_config(&mut self, name: String, w: &mut Window, cx: &mut Context<Self>) {
        let project = self.project_of(&self.directory);
        modal::confirm(
            &format!("Remover a configuração {name}?"),
            "Ela deixa de aparecer no painel Tarefas e no botão de executar.",
            "Remover",
            true,
            w,
            cx,
            move |v, _, cx| {
                if let Some(configs) = v.prefs.run_configs.get_mut(&project) {
                    configs.remove(&name);
                    if configs.target().is_none() {
                        v.prefs.run_configs.remove(&project);
                    }
                }
                v.persist();
                cx.notify();
            },
        );
    }

    /// Open the configuration dialog for the open folder's project, filled from `draft`:
    /// it changes that configuration when `saved`, and adds one otherwise.
    fn edit_run_config(&mut self, draft: Option<RunConfig>, saved: bool, w: &mut Window, cx: &mut Context<Self>) {
        let project = self.project_of(&self.directory);
        let dir = self.directory.clone();
        let read = cx.background_spawn(async move { Detected::read(&dir) });
        cx.spawn_in(w, async move |this, cx| {
            let detected = read.await;
            let _ = this.update_in(cx, |v, w, cx| v.open_run_form(project, draft, saved, detected, w, cx));
        })
        .detach();
    }

    fn open_run_form(
        &mut self,
        project: PathBuf,
        draft: Option<RunConfig>,
        saved: bool,
        detected: Detected,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tool = draft.as_ref().map(|c| c.tool).or(detected.tools.first().copied()).unwrap_or(RunTool::Command);
        let row = RunTool::ALL.iter().position(|&t| t == tool).unwrap_or_default();
        let titles: Vec<SharedString> = RunTool::ALL.iter().map(|t| t.title().into()).collect();
        let owner = cx.weak_entity();
        let form = cx.new(|cx| {
            let mut input = |value: &str, cx: &mut Context<RunForm>| {
                let value = value.to_owned();
                cx.new(|cx| {
                    let mut state = InputState::new(w, cx);
                    state.set_value(value, w, cx);
                    state
                })
            };
            let name = input(draft.as_ref().map_or("", |c| &c.name), cx);
            let task = input(draft.as_ref().map_or("", |c| &c.task), cx);
            let tool = cx.new(|cx| SelectState::new(SearchableVec::new(titles), Some(IndexPath::new(row)), w, cx));
            let subscriptions = vec![
                cx.subscribe_in(&task, w, |form: &mut RunForm, _, e: &InputEvent, w, cx| match e {
                    InputEvent::Change => cx.notify(),
                    InputEvent::PressEnter { .. } => form.submit(w, cx),
                    _ => {}
                }),
                cx.subscribe_in(&name, w, |form: &mut RunForm, _, e: &InputEvent, w, cx| {
                    if let InputEvent::PressEnter { .. } = e {
                        form.submit(w, cx);
                    }
                }),
                cx.subscribe(&tool, |_, _, _: &SelectEvent<SearchableVec<SharedString>>, cx| cx.notify()),
            ];
            RunForm {
                owner,
                project,
                editing: draft.as_ref().filter(|_| saved).map(|c| c.name.clone()),
                file: draft.and_then(|c| c.file),
                name,
                tool,
                task,
                detected,
                error: None,
                _subscriptions: subscriptions,
            }
        });
        let task = form.read(cx).task.clone();
        let initial = task.focus_handle(cx);
        let title = if form.read(cx).editing.is_some() { "Editar configuração" } else { "Nova configuração" };
        modal::form(title, px(500.), form.into(), &initial, &self.workspace_focus, w, cx);
        task.update(cx, |s, cx| s.focus(w, cx));
    }

    /// The run button beside the session chooser, naming what it runs when `named`;
    /// right-click manages the configurations.
    pub(crate) fn run_button(&self, named: bool, cx: &Context<Self>) -> impl IntoElement + use<> {
        let project = self.project_of(&self.directory);
        let configs = self.prefs.run_configs.get(&project).cloned().unwrap_or_default();
        let target = configs.target().map(|(config, saved)| (config.clone(), saved));
        let active = target.as_ref().map(|(config, _)| config.name.clone());
        let run = self.current_run();
        let state = run.map(|run| run.state);
        let busy = state.is_some_and(RunState::busy);
        let restart = busy && run.is_some_and(|run| Some(&run.name) == active.as_ref());
        let action = match &active {
            None => "Configurar execução (F1)".to_owned(),
            Some(_) if restart => "F1 reinicia".to_owned(),
            Some(name) => format!("Executar {name} (F1)"),
        };
        let label = match run {
            Some(Run { name, state: RunState::Starting, .. }) => format!("Iniciando {name} · {action}"),
            Some(Run { name, state: RunState::Running, .. }) => format!("Em execução: {name} · {action}"),
            Some(Run { name, state: RunState::Failed(code), .. }) => format!("{name} falhou (código {code}) · {action}"),
            _ => action,
        };
        let shown = target.as_ref().filter(|_| named).map(|(config, _)| config.short_name());
        let tip: SharedString = label.clone().into();
        let has_output = state.is_some();
        crate::chrome::tool_frame("run-project", label)
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            .on_click(cx.listener(|v, _, w, cx| v.run_project(w, cx)))
            .child(state_icon(state))
            .when_some(shown, |button, name| {
                button.w_auto().max_w(px(180.)).px(px(7.)).gap(px(6.)).child(
                    div().min_w_0().truncate().text_size(px(13.)).text_color(rgb(palette().text)).child(name),
                )
            })
            .context_menu({
                let this = cx.weak_entity();
                let names: Vec<String> = configs.items.iter().map(|c| c.name.clone()).collect();
                move |menu: PopupMenu, _, _| {
                    let item = |label: &'static str,
                                glyph: &'static str,
                                entry: Entry,
                                run: fn(&mut Phoenix, &mut Window, &mut Context<Phoenix>)| {
                        let this = this.clone();
                        menu_entry(label, glyph, entry).on_click(move |_, w, cx| {
                            let _ = this.update(cx, |v, cx| run(v, w, cx));
                        })
                    };
                    let mut menu = menu.min_w(px(240.));
                    if !names.is_empty() {
                        menu = menu.label("Configurações");
                        for name in &names {
                            let (this, chosen) = (this.clone(), name.clone());
                            let chosen_now = target.as_ref().is_some_and(|(config, saved)| *saved && config.name == *name);
                            let glyph = if chosen_now { "icons/circle-dot.svg" } else { "icons/circle.svg" };
                            menu = menu.item(menu_entry(name.clone(), glyph, Entry::Normal).on_click(move |_, _, cx| {
                                let _ = this.update(cx, |v, cx| v.choose_run_config(chosen.clone(), cx));
                            }));
                        }
                        menu = menu.separator();
                    }
                    let ready = |enabled: bool| if enabled { Entry::Normal } else { Entry::Disabled };
                    let on_target = |label: &'static str,
                                     glyph: &'static str,
                                     entry: Entry,
                                     act: fn(&mut Phoenix, RunConfig, bool, &mut Window, &mut Context<Phoenix>)| {
                        let (this, target) = (this.clone(), target.clone());
                        menu_entry(label, glyph, entry).on_click(move |_, w, cx| {
                            let Some((config, saved)) = target.clone() else { return };
                            let _ = this.update(cx, |v, cx| act(v, config, saved, w, cx));
                        })
                    };
                    let saved = target.as_ref().is_some_and(|&(_, saved)| saved);
                    menu.item(if restart {
                        item("Reiniciar (F1)", "icons/rotate-cw.svg", Entry::Normal, Phoenix::run_project)
                    } else {
                        item("Executar (F1)", "icons/play.svg", Entry::Normal, Phoenix::run_project)
                    })
                    .item(item("Parar", "icons/square.svg", ready(busy), Phoenix::stop_run))
                    .item(item("Ver saída", "icons/square-terminal.svg", ready(has_output), Phoenix::show_run_output))
                    .separator()
                    .item(item("Nova configuração…", "icons/plus.svg", Entry::Normal, |v, w, cx| {
                        v.edit_run_config(None, false, w, cx)
                    }))
                    .item(on_target(
                        if target.is_some() && !saved { "Salvar como configuração…" } else { "Editar configuração…" },
                        "icons/pencil.svg",
                        ready(target.is_some()),
                        |v, config, saved, w, cx| v.edit_run_config(Some(config), saved, w, cx),
                    ))
                    .item(on_target("Remover configuração", "icons/trash.svg", ready(saved), |v, config, _, w, cx| {
                        v.remove_run_config(config.name, w, cx)
                    }))
                }
            })
    }
}

/// The dialog that adds or edits a run configuration.
struct RunForm {
    owner: WeakEntity<Phoenix>,
    project: PathBuf,
    /// The name of the configuration being edited; `None` adds one.
    editing: Option<String>,
    /// The Makefile of the draft, kept while the tool stays Make.
    file: Option<PathBuf>,
    name: Entity<InputState>,
    tool: Entity<SelectState<SearchableVec<SharedString>>>,
    task: Entity<InputState>,
    detected: Detected,
    error: Option<&'static str>,
    _subscriptions: Vec<Subscription>,
}

impl RunForm {
    fn config(&self, cx: &App) -> RunConfig {
        let tool = self
            .tool
            .read(cx)
            .selected_index(cx)
            .and_then(|ix| RunTool::ALL.get(ix.row))
            .copied()
            .unwrap_or(RunTool::Command);
        let task = self.task.read(cx).value().trim().to_owned();
        let file = self.file.clone().filter(|_| tool == RunTool::Make);
        let mut config = RunConfig { name: String::new(), tool, task, file };
        let name = self.name.read(cx).value().trim().to_owned();
        config.name = if name.is_empty() { config.command_line(|f| self.detected.has(f)) } else { name };
        config
    }

    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let config = self.config(cx);
        if config.tool.needs_task() && config.task.is_empty() {
            self.error = Some("Informe a tarefa.");
            return cx.notify();
        }
        let (project, editing) = (self.project.clone(), self.editing.clone());
        let saved = self.owner.update(cx, |v, cx| {
            let result = v.prefs.run_configs.entry(project).or_default().save(editing.as_deref(), config);
            if result.is_ok() {
                v.persist();
                cx.notify();
            }
            result
        });
        match saved {
            Ok(Err(problem)) => {
                self.error = Some(problem);
                cx.notify();
            }
            Ok(Ok(())) | Err(_) => modal::cancel(w, cx),
        }
    }
}

impl Render for RunForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let config = self.config(cx);
        let suggestions = self.detected.tasks(config.tool);
        let chips = div().flex().flex_wrap().gap(px(6.)).children(suggestions.into_iter().enumerate().map(|(ix, task)| {
            let chosen = task == config.task;
            div()
                .id(("run-task", ix))
                .role(Role::Button)
                .aria_label(format!("Usar a tarefa {task}"))
                .aria_selected(chosen)
                .h(px(28.))
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(11.))
                .rounded(px(7.))
                .bg(rgb(if chosen { p.selected } else { p.raised }))
                .text_size(px(13.))
                .text_color(rgb(if chosen { p.text } else { p.muted }))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(palette().selected)).text_color(rgb(palette().text)))
                // A tick, so the choice does not rest on the fill alone.
                .when(chosen, |d| {
                    d.child(svg().path("icons/check.svg").size(px(13.)).flex_none().text_color(rgb(p.git_added)))
                })
                .child(task.clone())
                .on_click(cx.listener(move |form, _, w, cx| {
                    form.task.update(cx, |s, cx| s.set_value(task.clone(), w, cx));
                    cx.notify();
                }))
        }));
        let line = config.command_line(|f| self.detected.has(f));
        let title = if self.editing.is_some() { "Editar configuração" } else { "Nova configuração" };
        div()
            .flex()
            .flex_col()
            .child(dialog::header(
                "icons/play.svg",
                Tone::Accent,
                title,
                "Execute pelo painel Tarefas. F1 repete a última tarefa executada.",
                Some(Box::new(|_, w, cx| modal::cancel(w, cx))),
            ))
            .child(
                dialog::body()
                    .child(dialog::field(
                        "Ferramenta",
                        dialog::well(Select::new(&self.tool)).menu_max_h(px(260.)).accessibility_label("Ferramenta"),
                    ))
                    .child(dialog::field(
                        "Tarefa",
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(dialog::text_field(&self.task, w, cx).aria_label("Tarefa"))
                            .child(chips),
                    ))
                    .child(dialog::field(
                        "Nome",
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(dialog::text_field(&self.name, w, cx).aria_label("Nome"))
                            .child(dialog::hint(if line.is_empty() {
                                config.tool.placeholder().to_owned()
                            } else {
                                format!("Executa: {line}")
                            })),
                    ))
                    .when_some(self.error, |d, error| d.child(dialog::error(error))),
            )
            .child(
                dialog::footer()
                    .child(
                        Button::new("run-cancel")
                            .ghost()
                            .label("Cancelar")
                            .cursor_pointer()
                            .on_click(|_, w, cx| modal::cancel(w, cx)),
                    )
                    .child(
                        Button::new("run-save")
                            .primary()
                            .label("Salvar")
                            .cursor_pointer()
                            .on_click(cx.listener(|form, _, w, cx| form.submit(w, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{RunConfig, RunConfigs, RunTool, ant_targets, make_invocation, make_targets, npm_scripts};
    use std::{ffi::OsStr, path::Path};

    #[test]
    fn make_runs_the_selected_file_in_its_own_directory_with_literal_arguments() {
        let path = Path::new("nested dir/Bob's $build; test.mk");
        let (cwd, args) = make_invocation(path, "deploy-preview").unwrap();
        assert_eq!(cwd, Path::new("nested dir"));
        assert_eq!(args, ["-f", "Bob's $build; test.mk", "--", "deploy-preview"].map(OsStr::new));
        for target in ["-n", "--eval=x", "a;echo", "a|b", "$(cmd)", "a`n", "x=y"] {
            assert!(make_invocation(path, target).is_none());
        }
    }

    #[test]
    fn task_selector_deduplicates_repeated_rules_without_sorting() {
        assert_eq!(make_targets("run build:\nrun: dep\nbuild deploy:\n"), ["run", "build", "deploy"]);
    }

    #[test]
    fn build_files_offer_their_tasks() {
        let makefile = "INNO_DIR := C:\\Program Files\nVERSION := $(x)\n.PHONY: build run\n\nbuild:\n\tcargo build\nrun dev: build\n\tcargo run\n%.o: %.c\n";
        assert_eq!(make_targets(makefile), ["build", "run", "dev"]);
        assert_eq!(npm_scripts(r#"{"scripts":{"dev":"vite","build":"vite build"}}"#), ["dev", "build"]);
        assert_eq!(ant_targets(r#"<project><target name="jar" depends="x"><target name="clean"/></project>"#), ["jar", "clean"]);
    }

    #[test]
    fn each_tool_runs_its_task_and_prefers_the_project_wrapper() {
        let line = |tool, task: &str, wrapper: bool| {
            RunConfig { name: String::new(), tool, task: task.into(), file: None }.command_line(|_| wrapper)
        };
        assert_eq!(line(RunTool::Make, " run ", false), "make run");
        assert_eq!(line(RunTool::Make, "", false), "make");
        assert_eq!(line(RunTool::Npm, "dev", false), "npm run dev");
        assert_eq!(line(RunTool::Gradle, "run", true), ".\\gradlew.bat run");
        assert_eq!(line(RunTool::Gradle, "run", false), "gradle run");
        assert_eq!(line(RunTool::Maven, "package", true), ".\\mvnw.cmd package");
        assert_eq!(line(RunTool::Command, "make run", false), "make run");
    }

    #[test]
    fn the_button_names_the_task_without_its_tool_but_keeps_chosen_names() {
        let short = |name: &str, tool, task: &str| {
            RunConfig { name: name.into(), tool, task: task.into(), file: None }.short_name()
        };
        assert_eq!(short("make falha", RunTool::Make, "falha"), "falha");
        assert_eq!(short("npm run build:web", RunTool::Npm, "build:web"), "build:web");
        assert_eq!(short(".\\gradlew.bat clean", RunTool::Gradle, "clean"), "clean");
        assert_eq!(short("npm run 'a b'", RunTool::Npm, "'a b'"), "a b");
        assert_eq!(short("Servidor", RunTool::Make, "run"), "Servidor");
        assert_eq!(short("make", RunTool::Make, ""), "make");
        assert_eq!(short("cargo run", RunTool::Command, "cargo run"), "cargo run");
    }

    #[test]
    fn configurations_keep_unique_names_and_the_active_one() {
        let config = |name: &str| RunConfig { name: name.into(), tool: RunTool::Make, task: "run".into(), file: None };
        let mut configs = RunConfigs::default();
        configs.save(None, config("App")).unwrap();
        configs.save(None, config("Testes")).unwrap();
        assert_eq!(configs.active().unwrap().name, "App");
        assert!(configs.save(None, config("app")).is_err());
        configs.save(Some("App"), config("APP")).unwrap();
        assert_eq!(configs.items.len(), 2);
        assert_eq!(configs.active.as_deref(), Some("APP"));
        configs.remove("APP");
        assert_eq!(configs.active.as_deref(), Some("Testes"));
    }

    #[test]
    fn the_last_run_is_what_runs_next_until_saved_or_replaced() {
        let config = |name: &str, task: &str| {
            RunConfig { name: name.into(), tool: RunTool::Make, task: task.into(), file: None }
        };
        let name = |configs: &RunConfigs| configs.target().map(|(config, saved)| (config.name.clone(), saved));
        let mut configs = RunConfigs::default();
        assert_eq!(name(&configs), None);
        configs.ran(&config("make test", "test"), false);
        assert_eq!(name(&configs), Some(("make test".into(), false)));
        // Adding another configuration does not take the button over.
        configs.save(None, config("App", "run")).unwrap();
        assert_eq!(name(&configs), Some(("make test".into(), false)));
        // A profile keeps it across restarts, and older ones have none.
        let text = serde_json::to_string(&configs).unwrap();
        assert_eq!(serde_json::from_str::<RunConfigs>(&text).unwrap(), configs);
        let old: RunConfigs = serde_json::from_str(r#"{"active":"App","items":[{"name":"App","tool":"make"}]}"#).unwrap();
        assert_eq!(name(&old), Some(("App".into(), true)));
        // Saving the very task that ran last names it.
        configs.save(None, config("Testes", "test")).unwrap();
        assert_eq!(name(&configs), Some(("Testes".into(), true)));
        configs.ran(&config("App", "run"), true);
        assert_eq!(name(&configs), Some(("App".into(), true)));
    }
}
