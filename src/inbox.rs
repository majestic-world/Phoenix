//! Attention belongs to a live chat or pane, not to the currently displayed project.
use crate::{
    Phoenix,
    attention::{self, Attention, Notice, Source},
    modal,
    panes::Terminal,
    tabs::{Content, Tab},
};
use async_channel::Sender;
use gpui::{App, Context, Window};
use std::{path::Path, time::Duration};

impl Tab {
    pub(crate) fn attention<'a>(&'a self, cx: &'a App) -> impl Iterator<Item = (Source, &'static str, Attention)> + 'a {
        let chat = match &self.content {
            Content::Chat { tool, view, unread, .. } => {
                let reason = if view.read(cx).needs_input() { Some(Attention::Input) } else { unread.map(|n| n.reason) };
                reason.map(|reason| (Source::Chat(self.id), *tool, reason))
            }
            _ => None,
        };
        self.as_terminal().into_iter().flat_map(Terminal::panes)
            .filter_map(|pane| pane.unread.map(|n| (Source::Terminal(pane.id), pane.tool, n.reason)))
            .chain(chat)
    }

    fn owns_source(&self, source: Source) -> bool {
        match source {
            Source::Chat(id) => self.id == id && matches!(self.content, Content::Chat { .. }),
            Source::Terminal(id) => self.as_terminal().is_some_and(|terminal| terminal.pane(id).is_some()),
        }
    }
}

pub(crate) fn activation_channel(w: &mut Window, cx: &mut Context<Phoenix>) -> Sender<Source> {
    let (clicks, requests) = async_channel::unbounded();
    cx.spawn_in(w, async move |this, cx| {
        while let Ok(source) = requests.recv().await {
            while this.update_in(cx, |v, w, cx| v.open_attention(source, w, cx)).is_err() {
                // The Shell can dispatch a click while the window is on GPUI's update stack.
                if this.upgrade().is_none() { return; }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
        }
    }).detach();
    clicks
}

impl Phoenix {
    pub(crate) fn attention_items<'a>(&'a self, cx: &'a App) -> impl Iterator<Item = (&'a Path, Source, &'static str, Attention)> + 'a {
        self.tab_groups().flat_map(move |(folder, tabs)| tabs.iter().flat_map(move |tab| {
            tab.attention(cx).map(move |(source, tool, reason)| (folder, source, tool, reason))
        }))
    }

    fn visible_attention_source(&self, w: &Window, cx: &App) -> Option<Source> {
        if !w.is_window_active() || self.settings.is_some() || self.launcher_open || self.creator.is_some() || modal::is_open(cx) {
            return None;
        }
        if let Some(terminal) = self.current_terminal() {
            Some(Source::Terminal(terminal.focused().id))
        } else {
            self.active_chat().map(|_| Source::Chat(self.active))
        }
    }

    fn unread_attention(&mut self, source: Source) -> Option<&mut Option<Notice>> {
        self.tabs.iter_mut().chain(self.parked.values_mut().flat_map(|group| &mut group.items))
            .find_map(|tab| match (&mut tab.content, source) {
                (Content::Chat { unread, .. }, Source::Chat(id)) if tab.id == id => Some(unread),
                (Content::Terminal(terminal), Source::Terminal(id)) => terminal.pane_mut(id).map(|pane| &mut pane.unread),
                _ => None,
            })
    }

    pub(crate) fn signal_attention(
        &mut self, source: Source, tool: &str, reason: Attention, w: &Window, cx: &mut Context<Self>,
    ) {
        let seen = self.visible_attention_source(w, cx) == Some(source);
        let Some(unread) = self.unread_attention(source) else { return; };
        // A live question has its own lifetime; merely visiting the chat must not dismiss it.
        if reason != Attention::Input {
            let notice = Notice::new(reason);
            if !seen && unread.replace(notice).map(|n| n.reason) != Some(reason) {
                cx.notify();
            }
            if let crate::remote::Access::Online(server) = &self.remote {
                server.hub.signal(source, notice);
            }
        }
        attention::notify(w, tool, reason, source, &self.attention_clicks);
    }

    pub(crate) fn acknowledge_visible_attention(&mut self, w: &Window, cx: &mut Context<Self>) {
        if let Some(source) = self.visible_attention_source(w, cx) {
            self.acknowledge_attention(source, cx);
        }
    }

    fn acknowledge_attention(&mut self, source: Source, cx: &mut Context<Self>) {
        if self.unread_attention(source).and_then(Option::take).is_some() {
            cx.notify();
        }
    }

    pub(crate) fn open_attention(&mut self, source: Source, w: &mut Window, cx: &mut Context<Self>) {
        let Some((folder, tab)) = self.tab_groups().find_map(|(folder, tabs)| {
            tabs.iter().find(|tab| tab.owns_source(source)).map(|tab| (folder.to_owned(), tab.id))
        }) else { return; }; // The session can be closed before Windows delivers the click.
        let project = self.project_of(&folder);
        if let Some(workspace) = self.prefs.workspace_of(&project) {
            self.collapsed_workspaces.remove(workspace);
        }
        self.collapsed_projects.remove(&project);
        let switched = folder != self.directory;
        self.switch_folder(folder, w, cx);
        // Select the source pane before focusing the tab so a different pane's alert stays unread.
        if let Source::Terminal(pane) = source
            && let Some(terminal) = self.tabs.iter_mut().find(|item| item.id == tab).and_then(Tab::as_terminal_mut)
        {
            terminal.focus(pane);
        }
        self.activate_tab(tab, w, cx);
        self.acknowledge_attention(source, cx);
        if switched { self.persist(); }
    }
}
