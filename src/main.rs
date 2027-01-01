#![windows_subsystem = "windows"]
mod art;
mod browser;
mod attention;
mod changes;
mod chat;
mod chat_image;
mod chat_view;
mod dialog;
mod document;
mod crash;
mod chrome;
mod explorer;
mod file_icons;
mod files;
mod frame_rate;
mod inbox;
mod input;
mod installer;
mod panes;
mod paste;
mod patch_view;
mod modal;
mod keys;
mod repository;
mod remote;
mod resource_panel;
mod quota;
mod resources;
mod review;
mod search;
mod session;
mod settings;
mod shell;
mod skills;
mod surface;
mod tabs;
mod theme;
mod update_notice;
mod updater;
mod usage;
mod run;
mod workspace;
mod worktrees;
#[cfg(windows)]
mod title_bar;
use alacritty_terminal::term::TermMode;
use gpui::{prelude::*, *};
use gpui_kit::component::color_picker::ColorPickerState;
use session::{Session, Size};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};
actions!(terminal, [ForwardTab, BackwardTab, NewPowerShellTab, ToggleSettings, RunProject, SplitRight, SplitDown]);

const TOOLS: &[(&str, &str)] = &[
    ("PowerShell", "pwsh"),
    ("Codex", "codex"),
    ("Claude Code", "claude"),
    ("Oh My Pi", "omp"),
    ("OpenCode", "opencode2"),
];

fn is_agent_tool(tool: &str) -> bool {
    TOOLS.iter().any(|&(name, command)| name == tool && chat::Agent::for_command(command).is_some())
}

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum InspectorMode {
    #[default]
    Files,
    Git,
    Split,
    Tasks,
}

struct Phoenix {
    browser: Option<std::rc::Rc<browser::Browser>>,
    focus: FocusHandle,
    /// The pane whose program was last told it has keyboard focus.
    focused_terminal: Option<u64>,
    directory: PathBuf,
    workspace_focus: FocusHandle,
    size: Size,
    composing: input::TerminalComposition,
    /// Width of one terminal cell, the same in every pane.
    advance: f32,
    terminal_links: surface::TerminalLinks,
    terminal_drag: Option<surface::TerminalDrag>,
    /// Wheel motion accumulated per pane.
    wheel: surface::WheelAccumulator,
    /// Visible terminal cells copied each frame, kept to reuse the allocation.
    terminal_frame: Vec<alacritty_terminal::grid::Indexed<alacritty_terminal::term::cell::Cell>>,
    prefs: workspace::Profile,
    tabs: Vec<tabs::Tab>,
    parked: BTreeMap<PathBuf, tabs::ProjectTabs>,
    attention_clicks: async_channel::Sender<attention::Source>,
    active: u64,
    next: u64,
    /// The open preferences dialog.
    settings: Option<settings::page::Dialog>,
    /// The preferences tab shown, kept while the app runs.
    settings_tab: settings::page::SettingsTab,
    settings_scroll: [ScrollHandle; settings::page::SettingsTab::ALL.len()],
    skills: settings::skills::SkillsPage,
    remote: remote::Access,
    font_picker: settings::fonts::FontPicker,
    accent_pickers: Option<[Entity<ColorPickerState>; 2]>,
    /// One color picker per listed project, behind its swatch in the rail.
    project_pickers: HashMap<PathBuf, Entity<ColorPickerState>>,
    /// The workspace whose projects are being recolored, while its palette is open.
    workspace_picker: Option<(String, Entity<ColorPickerState>)>,
    workspace_rail: Entity<workspace::WorkspacePart>,
    terminal_surface: Entity<workspace::WorkspacePart>,
    tasks_view: Entity<workspace::WorkspacePart>,
    /// All visible panes share one invalidation scheduled for the next window frame.
    terminal_frame_scheduled: bool,
    footer_popover: Option<resources::FooterPopover>,
    /// Subscription limits of the agents, measured in the background.
    quotas: quota::Quotas,
    /// Installed PowerShell families, read on demand in Terminal preferences.
    shells: Option<Vec<shell::Installed>>,
    settings_shell_survey: Option<Task<()>>,
    notice: String,
    update_notice: update_notice::UpdateNotice,
    review: Option<Entity<review::Review>>,
    parked_reviews: HashMap<PathBuf, Entity<review::Review>>,
    git_results: HashMap<PathBuf, String>,
    explorer: Option<Entity<explorer::Explorer>>,
    context_folder: Option<PathBuf>,
    show_nav: Option<bool>,
    show_inspector: Option<bool>,
    /// Share of the available inspector space given to Files, kept only in this window.
    inspector_files_share: f32,
    /// Projects whose worktrees are hidden in the rail; the rest show them.
    collapsed_projects: HashSet<PathBuf>,
    /// The saved folder may be a linked worktree whose project is not yet known.
    restoring_worktree: bool,
    /// Workspaces whose projects are hidden in the rail, by name.
    collapsed_workspaces: HashSet<String>,
    /// The open "Criar worktree" dialog.
    creator: Option<worktrees::Creator>,
    /// Last worktree listing per project, or why Git could not list it.
    project_trees: HashMap<PathBuf, worktrees::ProjectListing>,
    launcher_open: bool,
    /// Whether the terminal held keyboard focus when the window was last deactivated.
    terminal_focus_on_return: bool,
    removing: Option<PathBuf>,
    /// The last run of a project's run configuration, by the folder it ran in.
    runs: HashMap<PathBuf, run::Run>,
    tasks: run::TaskPanel,
    /// The project search tab used last; the search opens on it again.
    search_scope: search::Scope,
}
impl Phoenix {
    fn launch(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.launch_mode(index, self.prefs.agent_chat, w, cx);
    }

    fn removing_folder(&self, folder: &std::path::Path) -> bool {
        self.removing.as_ref().is_some_and(|p| {
            folder.ancestors().any(|a| same_file::is_same_file(a, p).unwrap_or(true))
        })
    }

    /// Whether the open folder is a worktree being removed; nothing new may start in it.
    pub(crate) fn removing_here(&mut self, cx: &mut Context<Self>) -> bool {
        let removing = self.removing_folder(&self.directory);
        if removing {
            self.notice = "Aguarde a remoção da worktree.".into();
            cx.notify();
        }
        removing
    }

    /// The executable for `TOOLS[index]`, and a notice when PowerShell fell back to the
    /// other family.
    pub(crate) fn program(&self, index: usize) -> (std::ffi::OsString, Option<String>) {
        let (_, default) = TOOLS[index];
        match &self.prefs.programs[index] {
            Some(path) => (path.clone().into(), None),
            // The PowerShell tab follows the chosen family, found again at every launch.
            None if index == 0 => match shell::resolve(self.prefs.powershell) {
                Some((family, exe)) => {
                    let fallback = self.prefs.powershell.filter(|c| *c != family).map(|chosen| {
                        format!("{} não foi encontrado; usando {}.", chosen.title(), family.title())
                    });
                    (exe.into(), fallback)
                }
                None => (default.into(), None),
            },
            None => (default.into(), None),
        }
    }

    fn launch_mode(&mut self, index: usize, chat: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.start_agent_or_shell(index, chat, None, w, cx);
    }

    fn start_agent_or_shell(&mut self, index: usize, chat: bool, resume: Option<&str>, w: &mut Window, cx: &mut Context<Self>) -> Option<u64> {
        if self.removing_here(cx) {return None;}
        self.launch_at(index,chat,resume,None,w,cx)
    }

    fn insert_session(&mut self,tab:tabs::Tab,remote:Option<PathBuf>,cx:&mut Context<Self>){
        let background=remote.is_some();
        let id=tab.id;
        if let Some(folder)=remote.filter(|p|p!=&self.directory){
            let group=self.parked.entry(folder).or_default();
            if group.items.is_empty(){group.active=id;}
            group.items.push(tab);
        }else{
            self.tabs.push(tab);
            if background && self.tabs.len()==1{self.active=id;}
        }
        cx.notify();
    }

    fn launch_at(&mut self,index:usize,chat:bool,resume:Option<&str>,remote:Option<PathBuf>,w:&mut Window,cx:&mut Context<Self>)->Option<u64>{
        let activate=remote.is_none();
        let folder=remote.as_ref().unwrap_or(&self.directory);
        let (name, default) = TOOLS[index];
        let (program, fallback) = self.program(index);
        let agent = chat::Agent::for_command(default);
        let full_access = self.prefs.has_full_access(default);
        if chat && let Some(agent) = agent {
            // The preference is terminal-only when the agent has no native chat mode for it.
            let opened = chat::ChatSession::open_resuming(
                agent, &program, folder, full_access && agent.supports_full_chat(), resume.map(str::to_owned),
            );
            match opened {
                Ok(session) => {
                    let id = self.next + 1;
                    let view = cx.new(|cx| chat_view::ChatView::new(name, session, w, cx));
                    let lifecycle = cx.subscribe_in(&view, w, move |v, source, event: &chat_view::ChatLifecycle, w, cx| {
                        match event {
                            chat_view::ChatLifecycle::Attention(reason) => {
                                v.signal_attention(attention::Source::Chat(id), name, *reason, w, cx);
                            }
                            chat_view::ChatLifecycle::Closed => cx.notify(),
                            chat_view::ChatLifecycle::RecoverDraft if v.active_chat() == Some(source) => {
                                v.launch_mode(index, true, w, cx);
                                if let Some(target) = v.active_chat().filter(|target| *target != source) {
                                    source.update(cx, |s, cx| s.recover_draft_into(target, w, cx));
                                }
                            }
                            chat_view::ChatLifecycle::RecoverDraft => {}
                        }
                    });
                    let access = cx.subscribe_in(&view, w, move |v, source, event: &chat_view::ChangeAccess, w, cx| {
                        if v.active_chat() == Some(&source) {
                            v.change_agent_access(index, event.0, true, w, cx);
                        }
                    });
                    let cwd = folder.clone();
                    let limits = cx.subscribe(&view, move |v, _, event: &chat_view::LiveLimits, cx| {
                        v.limits_live(event.0, &event.1, &cwd, cx);
                    });
                    cx.subscribe_in(&view, w, |v, source, event: &chat_view::OpenFile, w, cx| {
                        if v.active_chat() == Some(source) {
                            v.open_document(event.0.clone(), w, cx);
                        }
                    }).detach();
                    let mut needed_input = false;
                    let mut last_state="";
                    cx.observe(&view, move |v, view, cx| {
                        v.invalidate_web(id,cx);
                        let pending = view.read(cx).needs_input();
                        let state=view.read(cx).web_state();
                        if state!=last_state {last_state=state;v.invalidate_web(0,cx);}
                        if std::mem::replace(&mut needed_input, pending) != pending {
                            cx.notify();
                        }
                    }).detach();
                    self.next = id;
                    self.insert_session(tabs::Tab {
                        id,
                        content: tabs::Content::Chat {
                            tool: name, view, unread: None, _lifecycle: lifecycle, _access: access, _limits: limits,
                        },
                    },remote,cx);
                    if activate {self.activate_tab(id,w,cx);}
                    return Some(id);
                }
                Err(error) => self.notice = format!("{name}: {error:#}"),
            }
            cx.notify();
            return None;
        }
        let size = self.size;
        let history = self.prefs.terminal_history;
        let opened = if self.prefs.resume_agents && let Some(agent) = agent {
            Session::open_agent(&program, folder, size, agent, full_access, history, resume)
        } else {
            Session::open(&program, folder, size, agent.filter(|_| full_access), history)
        };
        match opened {
            Ok(session) => {
                self.next += 1;
                let id = self.next;
                self.watch_terminal(id, name, &session, true, w, cx);
                self.insert_session(tabs::Tab::terminal(id,name,session,size),remote,cx);
                if activate {self.activate_tab(id,w,cx);}
                if let Some(message) = fallback { self.notice = message; }
                return Some(id);
            }
            Err(error) => {
                self.notice = format!("{name}: {error:#}. Check CLI paths or the project folder.")
            }
        }
        cx.notify();
        None
    }

    /// Repaint pane `id` as its terminal changes. With `alert`, an unattended exit or a
    /// bell asks for the user's attention.
    pub(crate) fn watch_terminal(
        &self, id: u64, name: &'static str, session: &Session, alert: bool,
        w: &mut Window, cx: &mut Context<Self>,
    ) {
        let updates = session.updates.clone();
        let exit = session.exit.clone();
        let bell = session.bell.clone();
        cx.spawn_in(w, async move |this, cx| {
            let mut announced_exit = false;
            while updates.recv().await.is_ok() {
                while this
                    .update_in(cx, |v, window, cx| {
                        v.invalidate_web(id,cx);
                        let visible = !v.launcher_open
                            && v.current_terminal().is_some_and(|t| t.pane(id).is_some());
                        let just_exited = !announced_exit && exit.lock().unwrap().is_some();
                        announced_exit |= just_exited;
                        let rang = bell.swap(false, std::sync::atomic::Ordering::Relaxed);
                        if alert && (just_exited || rang) {
                            // signal_attention ignores a closed pane; stopping it is not an unattended exit.
                            let event = if just_exited { attention::Attention::Exited } else { attention::Attention::Bell };
                            v.signal_attention(attention::Source::Terminal(id), name, event, window, cx);
                        }
                        if just_exited {
                            // The tab title also changes on exit.
                            cx.notify();
                        } else if visible && !v.terminal_frame_scheduled {
                            v.terminal_frame_scheduled = true;
                            // A hidden or cached surface may not render. Release the slot at
                            // the frame boundary, independent of which pane is drawn.
                            cx.on_next_frame(window, |v, _, cx| {
                                v.terminal_frame_scheduled = false;
                                App::notify(cx, v.terminal_surface.entity_id());
                            });
                        }
                    })
                    .is_err()
                {
                    // Win32 can dispatch this task while GPUI already has the window
                    // on its update stack. Keep the wake, even if it was the last one.
                    if this.upgrade().is_none() {
                        return;
                    }
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                }
            }
        })
        .detach();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let k = &event.keystroke;
        let m = &k.modifiers;
        if m.control
            && !m.alt
            && !m.shift
            && let Ok(number) = k.key.parse::<usize>()
            && (1..=TOOLS.len()).contains(&number)
        {
            self.launch(number - 1, window, cx);
            return;
        }
        let Some(s) = self.session() else {
            return;
        };
        let copy = m.control && !m.alt && k.key == "c";
        let selection = copy.then(|| s.grid.lock().unwrap().selection_to_string()).flatten();
        if copy && (m.shift || selection.is_some()) {
            // Like Windows Terminal: Ctrl+C copies a selection, otherwise it interrupts.
            if let Some(text) = selection {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            s.grid.lock().unwrap().selection = None;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        let paste = (m.control && !m.alt && k.key == "v") || (m.shift && k.key == "insert");
        // Unhandled clipboard formats leave the shortcut to the foreground program.
        if !(paste && self.paste_clipboard(window, cx)) {
            let Some(bytes) = keys::encode(k, event.prefer_character_input) else { return };
            if let Some(s) = self.session() {
                s.send(bytes);
            }
        }
        cx.stop_propagation();
    }

    /// Paste the clipboard's text or image into the focused terminal. Returns whether it held either.
    fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.session() else { return false };
        let Some(clipboard) = cx.read_from_clipboard() else { return false };
        if let Some(text) = clipboard.text() {
            paste::TerminalText::Clipboard(text).deliver(self, s, window, cx);
            return true;
        }
        let Some(image) = clipboard.into_entries().find_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(image),
            _ => None,
        }) else { return false };
        match s.paste_image(image) {
            Ok(errors) => cx.spawn(async move |this, cx| {
                if let Ok(error) = errors.recv().await {
                    let _ = this.update(cx, |v, cx| {
                        v.notice = format!("Não foi possível colar a imagem: {error}");
                        cx.notify();
                    });
                }
            }).detach(),
            Err(error) => {
                self.notice = format!("Não foi possível colar a imagem: {error}");
                cx.notify();
            }
        }
        true
    }
}
impl Render for Phoenix {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.hover_link(window.mouse_position(), window.modifiers().control, cx);
        self.render_workspace(window, cx)
            .track_focus(&self.workspace_focus)
            .capture_any_mouse_down(cx.listener(|v, _, w, _| {
                if v.browser.is_some() { browser::Browser::focus_host(w); }
            }))
            .capture_key_down(cx.listener(|v, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && v.browser.as_ref().is_some_and(|b| b.cancel_selection()) {
                    cx.stop_propagation(); cx.notify();
                }
            }))
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                if v.workspace_focus.is_focused(w)
                    && (v.active == 0 || v.launcher_open)
                    && k.modifiers.control
                    && !k.modifiers.alt
                    && !k.modifiers.shift
                    && let Ok(number) = k.key.parse::<usize>()
                    && (1..=TOOLS.len()).contains(&number)
                {
                    v.launch(number - 1, w, cx);
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|v, _: &ToggleSettings, w, cx| {
                if !modal::is_open(cx) && v.creator.is_none() && v.footer_popover.is_none() {
                    v.toggle_settings(w, cx);
                }
            }))
            .capture_action(cx.listener(|v, _: &RunProject, w, cx| {
                if !modal::is_open(cx) && v.settings.is_none() && v.creator.is_none() && v.footer_popover.is_none() {
                    v.run_project(w, cx);
                }
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|v, _: &search::ToggleSearch, w, cx| {
                v.toggle_search(w, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|v, _: &NewPowerShellTab, w, cx| {
                if modal::is_open(cx) || v.settings.is_some() || v.creator.is_some() || v.footer_popover.is_some() {
                    cx.stop_propagation();
                    return;
                }
                v.launch(0, w, cx);
                cx.stop_propagation();
            }))
    }
}
struct PhoenixAssets;

impl AssetSource for PhoenixAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon: &[u8] = match path {
            "explorer/new-file.svg" => include_bytes!("../assets/explorer/new-file.svg"),
            "explorer/new-folder.svg" => include_bytes!("../assets/explorer/new-folder.svg"),
            "explorer/refresh.svg" => include_bytes!("../assets/explorer/refresh.svg"),
            _ => return gpui_kit::assets::AllAssets.load(path),
        };
        Ok(Some(Cow::Borrowed(icon)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::AllAssets.list(path)?;
        paths.extend(
            ["explorer/new-file.svg", "explorer/new-folder.svg", "explorer/refresh.svg"]
                .into_iter()
                .filter(|name| name.starts_with(path))
                .map(SharedString::from),
        );
        Ok(paths)
    }
}

fn main() {
    if let Some(report) = crash::requested() {
        crash::show(report);
        return;
    }
    crash::install();
    session::initialize_environment();
    gpui_platform::application()
        .with_assets(PhoenixAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            document::init_make_syntax();
            cx.set_global(modal::Modal::default());
            let loaded = workspace::Profile::load();
            let notice = loaded.as_ref().err()
                .map(|error| format!("Preferências indisponíveis: {error}"))
                .unwrap_or_default();
            let prefs = loaded.unwrap_or_default();
            prefs.apply_appearance(cx);
            let font_picker = settings::fonts::init(&prefs.ui_font, cx);
            cx.bind_keys([
                // Inside the terminal Ctrl+T belongs to the program; Ctrl+Shift+T works anywhere.
                KeyBinding::new("ctrl-t", NewPowerShellTab, Some("!PhoenixTerminal")),
                KeyBinding::new("ctrl-shift-t", NewPowerShellTab, None),
                KeyBinding::new("ctrl-,", ToggleSettings, None),
                KeyBinding::new("f1", RunProject, None),
                KeyBinding::new("ctrl-s", document::SaveDocument, Some("PhoenixDocument")),
                KeyBinding::new("tab", ForwardTab, Some("PhoenixTerminal")),
                KeyBinding::new("shift-tab", BackwardTab, Some("PhoenixTerminal")),
                // Orca's split chords, with Ctrl for Cmd.
                KeyBinding::new("ctrl-\\", SplitRight, Some("PhoenixTerminal")),
                KeyBinding::new("ctrl-shift-\\", SplitDown, Some("PhoenixTerminal")),
                KeyBinding::new("ctrl-|", SplitDown, Some("PhoenixTerminal")),
            ]);
            search::bind_keys(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                // The caption is drawn by title_bar.rs.
                #[cfg(windows)]
                titlebar: Some(TitlebarOptions {
                    title: Some("Phoenix IDE".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title("Phoenix IDE");
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    let workspace_focus = cx.focus_handle();
                    window.focus(&workspace_focus, cx);
                    cx.on_focus(&focus, window, |v: &mut Phoenix, w, cx| v.sync_terminal_focus(w, cx)).detach();
                    cx.on_blur(&focus, window, |v: &mut Phoenix, w, cx| v.sync_terminal_focus(w, cx)).detach();
                    cx.observe_window_bounds(window, |v: &mut Phoenix, _, _| {
                        if let Some(browser) = &v.browser { browser.parent_moved(); }
                    }).detach();
                    let weak: WeakEntity<Phoenix> = cx.weak_entity();
                    window.on_window_should_close(cx, move |w, cx| {
                        weak.upgrade()
                            .is_none_or(|e| e.update(cx, |v, cx| v.may_exit(w, cx)))
                    });
                    // Worktrees created or removed outside the IDE show up on return.
                    cx.observe_window_activation(window, |v: &mut Phoenix, w, cx| {
                        if w.is_window_active() {
                            v.restore_terminal_focus(w, cx);
                            v.load_all_trees(cx);
                            v.limits_activated(cx);
                        } else {
                            v.terminal_focus_on_return = v.focus.is_focused(w);
                        }
                        v.sync_terminal_focus(w, cx);
                    })
                    .detach();
                    let quotas = quota::Quotas::new([prefs.claude_limits, prefs.codex_limits, prefs.deepseek_limits]);
                    let owner = cx.entity();
                    let workspace_rail = cx.new(|cx| workspace::WorkspacePart::new(&owner, Phoenix::workspace_bar, cx));
                    let terminal_surface = cx.new(|cx| workspace::WorkspacePart::new(&owner, |v, w, cx| v.surface(w, cx), cx));
                    let tasks_view = cx.new(|cx| workspace::WorkspacePart::new(&owner, Phoenix::tasks_panel, cx));
                    let collapsed_projects = prefs.folders.iter().filter(|root| Some(*root) != prefs.current.as_ref()).cloned().collect();
                    let restoring_worktree = prefs.current.as_ref().is_some_and(|dir| !prefs.folders.contains(dir));
                    let mut phoenix = Phoenix {
                        browser: None,
                        focus,
                        focused_terminal: None,
                        terminal_focus_on_return: false,
                        workspace_focus,
                        removing: None,
                        runs: HashMap::new(),
                        tasks: Default::default(),
                        search_scope: search::Scope::default(),
                        directory: prefs
                            .current
                            .clone()
                            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default()),
                        prefs,
                        review: None,
                        parked_reviews: HashMap::new(),
                        git_results: HashMap::new(),
                        explorer: None,
                        context_folder: None,
                        show_nav: None,
                        show_inspector: None,
                        inspector_files_share: 0.5,
                        collapsed_projects,
                        restoring_worktree,
                        collapsed_workspaces: HashSet::new(),
                        creator: None,
                        project_trees: HashMap::new(),
                        launcher_open: false,
                        tabs: Vec::new(),
                        parked: BTreeMap::new(),
                        attention_clicks: inbox::activation_channel(window, cx),
                        active: 0,
                        next: 0,
                        settings: None,
                        settings_tab: Default::default(),
                        settings_scroll: std::array::from_fn(|_| ScrollHandle::new()),
                        skills: Default::default(),
                        remote: Default::default(),
                        font_picker,
                        accent_pickers: None,
                        workspace_rail,
                        terminal_surface,
                        tasks_view,
                        terminal_frame_scheduled: false,
                        footer_popover: None,
                        quotas,
                        shells: None,
                        settings_shell_survey: None,
                        notice,
                        update_notice: Default::default(),
                        size: Size(80, 24),
                        composing: Default::default(),
                        project_pickers: HashMap::new(),
                        workspace_picker: None,
                        advance: 8.,
                        terminal_links: surface::TerminalLinks::default(),
                        terminal_drag: None,
                        wheel: Default::default(),
                        terminal_frame: Vec::new(),
                    };
                    if let Err(error) = phoenix.prefs.frame_rate.apply(window) {
                        phoenix.notice = error.into();
                    }
                    if phoenix.prefs.web_auto { phoenix.start_web(window,cx); }
                    phoenix.load_all_trees(cx);
                    phoenix.check_for_update(cx);
                    phoenix.start_limits(window, cx);
                    if phoenix.prefs.resume_agents && phoenix.prefs.pending_agents.contains_key(&phoenix.directory) {
                        cx.defer_in(window, |v, w, cx| v.resume_current(w, cx));
                    }
                    phoenix
                })
            })
            .expect("open Phoenix window");
            cx.activate(true);
        });
}
