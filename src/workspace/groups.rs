//! Names in the rail: projects the user renamed and workspaces that group projects.
//! Only the profile changes; folders on disk keep their names and places.
use super::{
    Entry, Preferences, SessionsByFolder, attention_badge, attention_summary, button, folder_name, hex_color, live_count,
    menu_entry, project_places, small_button, wash,
};
use crate::{
    Phoenix,
    dialog::{self, Tone},
    modal,
    theme::palette,
};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Icon,
    button::{Button, ButtonVariants},
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
    input::{InputEvent, InputState},
    menu::{ContextMenuExt, PopupMenu},
    tooltip::Tooltip,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

impl Preferences {
    /// The name the rail shows for a project: the user's, else its folder's.
    pub(crate) fn project_name(&self, root: &Path) -> String {
        self.project_names.get(root).cloned().unwrap_or_else(|| folder_name(root))
    }

    /// An empty name, or the folder's own, drops the custom name.
    fn rename_project(&mut self, root: &Path, name: &str) {
        let name = name.trim();
        if name.is_empty() || name == folder_name(root) {
            self.project_names.remove(root);
        } else {
            self.project_names.insert(root.to_owned(), name.to_owned());
        }
    }

    /// The workspace that lists `root`. A group another instance deleted lists nothing.
    pub(crate) fn workspace_of(&self, root: &Path) -> Option<&str> {
        let name = self.project_workspaces.get(root)?;
        self.workspaces.contains(name).then_some(name.as_str())
    }

    pub(super) fn workspace_members<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a PathBuf> {
        self.folders.iter().filter(move |root| self.workspace_of(root) == Some(name))
    }

    /// Give every project in the workspace `color`, or back the theme's with `None`.
    fn color_workspace(&mut self, name: &str, color: Option<u32>) {
        let members: Vec<PathBuf> = self.workspace_members(name).cloned().collect();
        for root in members {
            match color {
                Some(color) => self.project_colors.insert(root, color),
                None => self.project_colors.remove(&root),
            };
        }
    }

    /// `name` trimmed, if no other workspace has it in any letter case.
    fn workspace_name(&self, name: &str, renaming: Option<&str>) -> Result<String, &'static str> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Dê um nome ao workspace.");
        }
        let key = name.to_lowercase();
        if self.workspaces.iter().any(|w| Some(w.as_str()) != renaming && w.to_lowercase() == key) {
            return Err("Já existe um workspace com esse nome.");
        }
        Ok(name.to_owned())
    }

    fn add_workspace(&mut self, name: &str) -> Result<String, &'static str> {
        let name = self.workspace_name(name, None)?;
        self.workspaces.push(name.clone());
        Ok(name)
    }

    /// The workspace keeps its place and its projects.
    fn rename_workspace(&mut self, old: &str, name: &str) -> Result<String, &'static str> {
        let name = self.workspace_name(name, Some(old))?;
        if let Some(slot) = self.workspaces.iter_mut().find(|w| *w == old) {
            slot.clone_from(&name);
        }
        for group in self.project_workspaces.values_mut().filter(|w| *w == old) {
            group.clone_from(&name);
        }
        Ok(name)
    }

    /// Its projects return to the rail's root.
    fn remove_workspace(&mut self, name: &str) {
        self.workspaces.retain(|w| w != name);
        self.project_workspaces.retain(|_, w| w != name);
    }

    pub(super) fn move_project(&mut self, root: &Path, workspace: Option<&str>) {
        match workspace {
            Some(name) => {
                self.project_workspaces.insert(root.to_owned(), name.to_owned());
            }
            None => {
                self.project_workspaces.remove(root);
            }
        }
    }
}

type Submit = Box<dyn Fn(&mut Phoenix, &str, &mut Window, &mut Context<Phoenix>) -> Result<(), &'static str>>;

/// A modal that asks for one name; Enter submits and a rejected name shows why.
struct NameForm {
    owner: WeakEntity<Phoenix>,
    title: &'static str,
    glyph: &'static str,
    detail: SharedString,
    action: &'static str,
    input: Entity<InputState>,
    error: Option<&'static str>,
    submit: Submit,
    _enter: Subscription,
}

impl NameForm {
    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self.input.read(cx).value().to_string();
        let submit = &self.submit;
        match self.owner.update(cx, |v, cx| submit(v, &value, w, cx)) {
            Ok(Err(problem)) => {
                self.error = Some(problem);
                cx.notify();
            }
            Ok(Ok(())) | Err(_) => modal::cancel(w, cx),
        }
    }
}

impl Render for NameForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(dialog::header(
                self.glyph,
                Tone::Accent,
                self.title,
                self.detail.clone(),
                Some(Box::new(|_, w, cx| modal::cancel(w, cx))),
            ))
            .child(
                dialog::body()
                    .child(dialog::field("Nome", dialog::text_field(&self.input, w, cx).aria_label("Nome")))
                    .when_some(self.error, |d, error| d.child(dialog::error(error))),
            )
            .child(
                dialog::footer()
                    .child(
                        Button::new("name-cancel")
                            .ghost()
                            .label("Cancelar")
                            .cursor_pointer()
                            .on_click(|_, w, cx| modal::cancel(w, cx)),
                    )
                    .child(
                        Button::new("name-submit")
                            .primary()
                            .label(self.action)
                            .cursor_pointer()
                            .on_click(cx.listener(|form, _, w, cx| form.submit(w, cx))),
                    ),
            )
    }
}

/// What a name dialog shows before the user types.
struct Ask {
    title: &'static str,
    glyph: &'static str,
    detail: String,
    placeholder: String,
    value: String,
    action: &'static str,
}

impl Phoenix {
    fn ask_name(
        &mut self,
        ask: Ask,
        submit: impl Fn(&mut Phoenix, &str, &mut Window, &mut Context<Phoenix>) -> Result<(), &'static str> + 'static,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = cx.weak_entity();
        let input = cx.new(|cx| {
            let mut state = InputState::new(w, cx).placeholder(ask.placeholder);
            state.set_value(ask.value, w, cx);
            state
        });
        let form = cx.new(|cx| NameForm {
            owner,
            title: ask.title,
            glyph: ask.glyph,
            detail: ask.detail.into(),
            action: ask.action,
            _enter: cx.subscribe_in(&input, w, |form: &mut NameForm, _, e: &InputEvent, w, cx| {
                if let InputEvent::PressEnter { .. } = e {
                    form.submit(w, cx);
                }
            }),
            input: input.clone(),
            error: None,
            submit: Box::new(submit),
        });
        let initial = input.focus_handle(cx);
        modal::form(ask.title, px(420.), form.into(), &initial, &self.workspace_focus, w, cx);
        input.update(cx, |s, cx| {
            s.focus(w, cx);
            s.select_all(w, cx);
        });
    }

    pub(super) fn ask_project_name(&mut self, root: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask {
            title: "Renomear projeto",
            glyph: "icons/pencil.svg",
            detail: format!("Só o nome no painel muda; a pasta {} continua a mesma.", folder_name(&root)),
            placeholder: folder_name(&root),
            value: self.prefs.project_name(&root),
            action: "Renomear",
        };
        self.ask_name(ask, move |v, name, _, cx| {
            v.prefs.rename_project(&root, name);
            v.persist();
            cx.notify();
            Ok(())
        }, w, cx);
    }

    pub(super) fn restore_project_name(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.prefs.project_names.remove(root).is_some() {
            self.persist();
            cx.notify();
        }
    }

    /// Ask for a name and add a workspace; `project`, if any, moves into it.
    pub(super) fn ask_new_workspace(&mut self, project: Option<PathBuf>, w: &mut Window, cx: &mut Context<Self>) {
        let detail = match &project {
            Some(root) => format!("{} será movido para ele.", self.prefs.project_name(root)),
            None => "Agrupe projetos no painel. As pastas no disco não mudam.".to_owned(),
        };
        let ask = Ask {
            title: "Novo workspace",
            glyph: "icons/layers-plus.svg",
            detail,
            placeholder: "Nome do workspace".into(),
            value: String::new(),
            action: "Criar",
        };
        self.ask_name(ask, move |v, name, _, cx| {
            let name = v.prefs.add_workspace(name)?;
            if let Some(root) = &project {
                v.prefs.move_project(root, Some(&name));
            }
            v.persist();
            cx.notify();
            Ok(())
        }, w, cx);
    }

    fn ask_workspace_name(&mut self, old: String, w: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask {
            title: "Renomear workspace",
            glyph: "icons/layers.svg",
            detail: "Os projetos continuam nele.".into(),
            placeholder: "Nome do workspace".into(),
            value: old.clone(),
            action: "Renomear",
        };
        self.ask_name(ask, move |v, name, _, cx| {
            let name = v.prefs.rename_workspace(&old, name)?;
            if v.collapsed_workspaces.remove(&old) {
                v.collapsed_workspaces.insert(name);
            }
            v.persist();
            cx.notify();
            Ok(())
        }, w, cx);
    }

    /// Its projects return to the rail's root or leave the rail with it; nothing on disk changes.
    fn remove_workspace(&mut self, name: String, w: &mut Window, cx: &mut Context<Self>) {
        let members: Vec<PathBuf> = self.prefs.workspace_members(&name).cloned().collect();
        if members.is_empty() {
            self.forget_workspace(&name);
            self.persist();
            return cx.notify();
        }
        let (detail, remove, title) = match members.as_slice() {
            [root] => (
                "O projeto dele pode voltar para a raiz da lista ou sair da lista junto com o workspace. Nada é apagado do disco.".to_owned(),
                "Remover projeto",
                format!("Remover {} da lista?", self.prefs.project_name(root)),
            ),
            _ => (
                format!(
                    "Os {} projetos dele podem voltar para a raiz da lista ou sair da lista junto com o workspace. Nada é apagado do disco.",
                    members.len()
                ),
                "Remover projetos",
                format!("Remover os projetos de {name} da lista?"),
            ),
        };
        let removed = name.clone();
        modal::choose(
            &format!("Excluir o workspace {name}?"),
            &detail,
            ("Mover para a raiz", move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                v.forget_workspace(&name);
                v.persist();
                cx.notify();
            }),
            (remove, move |v: &mut Self, w: &mut Window, cx: &mut Context<Self>| {
                v.remove_projects(members, &title, move |v| v.forget_workspace(&removed), w, cx)
            }),
            w,
            cx,
        );
    }

    /// Open a palette on the workspace's header; a pick colors all its projects.
    fn pick_workspace_color(&mut self, name: String, w: &mut Window, cx: &mut Context<Self>) {
        // Projects of different colors have no current one to show.
        let shared = {
            let mut colors = self.prefs.workspace_members(&name).map(|root| self.project_color(root));
            colors.next().filter(|first| colors.all(|color| color == *first))
        };
        let picker = cx.new(|cx| {
            let mut state = ColorPickerState::new(w, cx);
            if let Some(color) = shared {
                state = state.default_value(rgb(color));
            }
            state.set_open(true, cx);
            state
        });
        cx.observe(&picker, |v, picker, cx| {
            if !picker.read(cx).is_open() {
                v.workspace_picker = None;
                cx.notify();
            }
        })
        .detach();
        let owner = name.clone();
        cx.subscribe(&picker, move |v, _, event: &ColorPickerEvent, cx| {
            let ColorPickerEvent::Change(Some(color)) = event else { return };
            v.prefs.color_workspace(&owner, Some(hex_color(*color)));
            v.persist();
            cx.notify();
        })
        .detach();
        // Clicks in the palette must not reach the native page.
        if let Some(browser) = &self.browser {
            browser.hide();
        }
        self.workspace_picker = Some((name, picker));
        cx.notify();
    }

    fn forget_workspace(&mut self, name: &str) {
        self.prefs.remove_workspace(name);
        self.collapsed_workspaces.remove(name);
    }

    /// Put a project in a workspace, opened so the project stays in view, or at the root.
    pub(super) fn move_project(&mut self, root: &Path, workspace: Option<&str>, cx: &mut Context<Self>) {
        self.prefs.move_project(root, workspace);
        if let Some(name) = workspace {
            self.collapsed_workspaces.remove(name);
        }
        self.persist();
        cx.notify();
    }

    /// A workspace header (collapses its projects) and the projects in it.
    pub(super) fn workspace_group(
        &self,
        k: usize,
        name: &str,
        sessions: &SessionsByFolder<'_>,
        cx: &Context<Self>,
    ) -> Div {
        let open = !self.collapsed_workspaces.contains(name);
        let members: Vec<(usize, &PathBuf)> = self
            .prefs
            .folders
            .iter()
            .enumerate()
            .filter(|(_, root)| self.prefs.workspace_of(root) == Some(name) && self.listed_in_rail(root))
            .collect();
        // Like a collapsed project, a collapsed workspace carries what it hides.
        let (mut active, mut live, mut pending) = (false, 0, 0);
        let mut pending_folders = HashSet::new();
        for (_, root) in &members {
            for (path, _) in project_places(root, self.known_trees(root)) {
                active |= path == self.directory;
                if !open {
                    let counts = sessions.get(path).copied().unwrap_or_default();
                    live += counts.running;
                    if counts.attention > 0 && pending_folders.insert(path) {
                        pending += counts.attention;
                    }
                }
            }
        }
        let id = format!("workspace-{k}");
        let toggle = name.to_owned();
        let header = button(id.clone(), format!("Workspace: {name}"), wash(palette().text, 0.06))
            .group(id.clone())
            .aria_expanded(open)
            .w_full()
            .h(px(30.))
            .flex_shrink_0()
            .gap(px(8.))
            .px(px(8.))
            .rounded(px(4.))
            .text_size(px(13.))
            .on_click(cx.listener(move |v, _, _, cx| {
                if !v.collapsed_workspaces.remove(&toggle) {
                    v.collapsed_workspaces.insert(toggle.clone());
                }
                cx.notify();
            }))
            // As wide as a project's tile, so the members' indent alone sets the names apart.
            .child(
                div()
                    .id(format!("workspace-color-{k}"))
                    .relative()
                    .flex_none()
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    // Only anchors the palette: otherwise the icon folds the group like the rest.
                    .when_some(self.workspace_picker.as_ref().filter(|(open, _)| open == name), |d, (_, picker)| {
                        d.on_click(|_, _, cx| cx.stop_propagation()).child(
                            div().absolute().inset_0().child(
                                ColorPicker::new(picker)
                                    .icon(Icon::empty().size(px(18.)))
                                    .accessibility_label(format!("Cor dos projetos de {name}")),
                            ),
                        )
                    })
                    .child(
                        svg()
                            .path("icons/layers.svg")
                            .size(px(14.))
                            .text_color(rgb(if active { palette().accent } else { palette().muted })),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if active { palette().text } else { palette().muted }))
                    .child(name.to_owned()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(13.))
                    .text_color(rgb(palette().faint))
                    .child(members.len().to_string()),
            )
            .child(div().flex_1())
            .when(!open && live > 0, |r| r.child(live_count(live)))
            .when(pending > 0, |r| r
                .aria_description(attention_summary(pending))
                .child(attention_badge(pending.to_string())))
            .child({
                let workspace = name.to_owned();
                small_button(format!("add-project-{k}"), format!("Adicionar projeto em {name}"), "icons/plus.svg")
                    .invisible()
                    .group_hover(id.clone(), |s| s.visible())
                    .tooltip(|w, cx| Tooltip::new("Adicionar projeto").build(w, cx))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        cx.stop_propagation();
                        v.add_project(Some(workspace.clone()), w, cx);
                    }))
            })
            .child(
                div()
                    .flex_none()
                    .when(open, |c| c.invisible().group_hover(id.clone(), |s| s.visible()))
                    .child(
                        svg()
                            .path(if open { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" })
                            .size(px(12.))
                            .text_color(rgb(palette().muted)),
                    ),
            )
            .context_menu({
                let (this, name) = (cx.weak_entity(), name.to_owned());
                let empty = self.prefs.workspace_members(&name).next().is_none();
                let custom = self.prefs.workspace_members(&name).any(|root| self.prefs.project_colors.contains_key(root));
                move |menu: PopupMenu, _, _| {
                    let item = |label: &'static str,
                                glyph: &'static str,
                                entry: Entry,
                                run: fn(&mut Phoenix, String, &mut Window, &mut Context<Phoenix>)| {
                        let (this, name) = (this.clone(), name.clone());
                        menu_entry(label, glyph, entry).on_click(move |_, w, cx| {
                            let _ = this.update(cx, |v, cx| run(v, name.clone(), w, cx));
                        })
                    };
                    menu.min_w(px(220.))
                        .item(item("Adicionar projeto…", "icons/folder-plus.svg", Entry::Normal, |v, name, w, cx| {
                            v.add_project(Some(name), w, cx)
                        }))
                        .item(item("Renomear…", "icons/pencil.svg", Entry::Normal, Phoenix::ask_workspace_name))
                        .when(!empty, |menu| {
                            menu.item(item("Mudar cor dos projetos…", "icons/palette.svg", Entry::Normal, Phoenix::pick_workspace_color))
                        })
                        .when(custom, |menu| {
                            menu.item(item("Restaurar cores padrão", "icons/rotate-ccw.svg", Entry::Normal, |v, name, _, cx| {
                                v.prefs.color_workspace(&name, None);
                                v.persist();
                                cx.notify();
                            }))
                        })
                        .separator()
                        .item(item("Excluir workspace", "icons/trash.svg", Entry::Danger, Phoenix::remove_workspace))
                }
            });
        let group = div().flex().flex_col().gap(px(2.)).child(header);
        if !open {
            return group;
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .pl(px(8.));
        if members.is_empty() {
            body = body.child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .text_size(px(13.))
                    .text_color(rgb(palette().faint))
                    .child("Vazio. Mova projetos para cá pelo menu de contexto."),
            );
        }
        for (i, root) in members {
            body = body.child(self.project_group(i, root, sessions, cx));
        }
        group.child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::Preferences;
    use std::path::{Path, PathBuf};

    #[test]
    fn workspaces_keep_unique_names_and_their_projects_through_renames_and_removal() {
        let mut prefs = Preferences { folders: vec!["a".into(), "b".into()], ..Default::default() };
        let rust = prefs.add_workspace("  Rust ").unwrap();
        assert_eq!(rust, "Rust");
        assert!(prefs.add_workspace("rust").is_err());
        assert!(prefs.add_workspace("   ").is_err());
        prefs.add_workspace("Go").unwrap();
        prefs.move_project(Path::new("a"), Some("Rust"));
        assert!(prefs.rename_workspace("Rust", "go").is_err());
        assert_eq!(prefs.rename_workspace("Rust", "RUST").unwrap(), "RUST");
        assert_eq!(prefs.workspaces, ["RUST", "Go"]);
        assert_eq!(prefs.workspace_of(Path::new("a")), Some("RUST"));
        assert_eq!(prefs.workspace_of(Path::new("b")), None);
        prefs.remove_workspace("RUST");
        assert_eq!(prefs.workspace_of(Path::new("a")), None);
        assert!(prefs.project_workspaces.is_empty());
    }

    #[test]
    fn a_project_named_like_its_folder_or_left_blank_shows_the_folder_name() {
        let root = PathBuf::from(r"C:\src\phoenix");
        let mut prefs = Preferences::default();
        prefs.rename_project(&root, " Phoenix IDE ");
        assert_eq!(prefs.project_name(&root), "Phoenix IDE");
        prefs.rename_project(&root, "phoenix");
        assert!(prefs.project_names.is_empty());
        prefs.rename_project(&root, "Outro");
        prefs.rename_project(&root, "  ");
        assert_eq!(prefs.project_name(&root), "phoenix");
    }

    #[test]
    fn concurrent_instances_merge_names_and_groups_and_keep_a_renamed_workspace_in_place() {
        let mut base = Preferences { folders: vec!["a".into(), "b".into()], ..Default::default() };
        base.add_workspace("Rust").unwrap();
        base.add_workspace("Go").unwrap();
        base.move_project(Path::new("a"), Some("Rust"));

        let mut mine = base.clone();
        mine.rename_workspace("Rust", "Rust 2").unwrap();
        mine.rename_project(Path::new("b"), "Bravo");
        let mut untouched = base.clone();
        mine.rebase(&base, &mut untouched);
        assert_eq!(untouched.workspaces, ["Rust 2", "Go"]);

        // Meanwhile another instance added a workspace and grouped b.
        let mut latest = base.clone();
        latest.add_workspace("Web").unwrap();
        latest.move_project(Path::new("b"), Some("Web"));
        mine.rebase(&base, &mut latest);
        assert_eq!(latest.workspaces, ["Go", "Web", "Rust 2"]);
        assert_eq!(latest.workspace_of(Path::new("a")), Some("Rust 2"));
        assert_eq!(latest.workspace_of(Path::new("b")), Some("Web"));
        assert_eq!(latest.project_name(Path::new("b")), "Bravo");
    }

    #[test]
    fn concurrent_instances_keep_each_others_favorites() {
        let mut base = Preferences { folders: vec!["a".into(), "b".into(), "c".into()], ..Default::default() };
        base.favorites.insert("a".into());
        let mut mine = base.clone();
        mine.favorites.remove(Path::new("a"));
        mine.favorites.insert("b".into());
        mine.favorites_only = true;
        let mut latest = base.clone();
        latest.favorites.insert("c".into());
        mine.rebase(&base, &mut latest);
        assert_eq!(latest.favorites, ["b", "c"].map(PathBuf::from).into());
        assert!(latest.favorites_only);
    }
}
