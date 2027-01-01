//! The preferences dialog: its sections, the navigation and search over them, and its frame.
use super::preferences_folder;
use crate::{Phoenix, dialog, theme::*, workspace::wash};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    FocusTrapElement, Icon, IconName,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
    tooltip::Tooltip,
};

const WIDTH: f32 = 1024.;
const HEIGHT: f32 = 800.;
const RADIUS: f32 = 14.;
const NAVIGATION: f32 = 212.;
/// Narrower windows keep only the icons of the navigation.
const COMPACT_BELOW: f32 = 760.;

/// The open dialog. Closing drops it, and its search with it.
pub(crate) struct Dialog {
    focus: FocusHandle,
    search: Entity<InputState>,
    /// What the field holds, folded for matching; the navigation shows while it is empty.
    query: String,
    results_scroll: ScrollHandle,
    _search: Subscription,
}

/// The tabs of the dialog; it opens on the one used last.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Appearance,
    Agents,
    Skills,
    Terminal,
    Remote,
}

impl SettingsTab {
    pub(crate) const ALL: [Self; 6] =
        [Self::General, Self::Appearance, Self::Agents, Self::Skills, Self::Terminal, Self::Remote];

    fn label(self) -> &'static str {
        match self {
            Self::General => "Geral",
            Self::Agents => "Agentes",
            Self::Skills => "Skills",
            Self::Terminal => "Terminal",
            Self::Appearance => "Aparência",
            Self::Remote => "Acesso remoto",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::General => "icons/settings-2.svg",
            Self::Agents => "icons/bot.svg",
            Self::Skills => "icons/sparkles.svg",
            Self::Terminal => "icons/square-terminal.svg",
            Self::Appearance => "icons/palette.svg",
            Self::Remote => "icons/globe.svg",
        }
    }

    /// Whether a rule sets this tab apart from the one before it.
    fn starts_group(self) -> bool {
        matches!(self, Self::Agents | Self::Remote)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Sessions,
    Performance,
    Worktrees,
    Updates,
    Theme,
    Interface,
    Accent,
    Tools,
    Limits,
    Skills,
    PowerShell,
    History,
    Remote,
}

impl Section {
    const ALL: [Self; 13] = [
        Self::Sessions, Self::Performance, Self::Worktrees, Self::Updates,
        Self::Theme, Self::Interface, Self::Accent,
        Self::Tools, Self::Limits, Self::Skills,
        Self::PowerShell, Self::History, Self::Remote,
    ];

    /// Its tab, and the words it answers to besides the tab's name.
    fn index(self) -> (SettingsTab, &'static str) {
        match self {
            Self::Sessions => (SettingsTab::General, "sessões de agentes interface chat terminal retomar"),
            Self::Performance => (SettingsTab::General, "desempenho limite de quadros por segundo fps gpu"),
            Self::Worktrees => (SettingsTab::General, "worktrees pasta"),
            Self::Updates => (SettingsTab::General, "atualizações versão instalada verificar"),
            Self::Theme => (SettingsTab::Appearance, "tema cores paleta claro escuro contraste grafite atlântico deep blue"),
            Self::Interface => (SettingsTab::Appearance, "interface ícones de arquivos e pastas fonte do app letra"),
            Self::Accent => (SettingsTab::Appearance, "cor primária texto dos botões destaque"),
            Self::Tools => (SettingsTab::Agents, "ferramentas executável acesso completo permissões claude code codex oh my pi opencode powershell path"),
            Self::Limits => (SettingsTab::Agents, "limites de uso cotas saldo claude codex deepseek"),
            Self::Skills => (SettingsTab::Skills, "instalar atualizar remover github"),
            Self::PowerShell => (SettingsTab::Terminal, "powershell versão windows winget"),
            Self::History => (SettingsTab::Terminal, "histórico linhas rolagem scrollback memória"),
            Self::Remote => (SettingsTab::Remote, "phoenix web tailscale celular dispositivos navegador iniciar automaticamente"),
        }
    }

    /// Whether every word of a folded `query` appears in what the section is about.
    fn answers(self, query: &str) -> bool {
        let (tab, words) = self.index();
        let words = fold(&format!("{} {words}", tab.label()));
        query.split_whitespace().all(|word| words.contains(word))
    }
}

/// Lowercase without Portuguese accents, so "icones" finds "Ícones".
fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).map(|c| match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    }).collect()
}

impl Phoenix {
    pub fn open_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Dropping the UI task prevents an older survey from updating a new opening.
        self.settings_shell_survey = None;
        self.shells = None;
        let search = cx.new(|cx| InputState::new(w, cx).placeholder("Procurar"));
        let subscription = cx.subscribe(&search, |v, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && let Some(dialog) = &mut v.settings {
                dialog.query = fold(search.read(cx).value().trim());
                dialog.results_scroll.set_offset(Point::default());
                v.load_settings_sections(cx);
            }
        });
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        self.settings = Some(Dialog {
            focus, search, query: String::new(), results_scroll: ScrollHandle::new(), _search: subscription,
        });
        self.prepare_font_picker(w, cx);
        self.sync_accent_picker(w, cx);
        self.load_settings_sections(cx);
    }

    /// Close the dialog and go back to what it covers.
    pub(crate) fn close_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.settings = None;
        if self.launcher_open {
            w.focus(&self.workspace_focus, cx);
            cx.notify();
        } else {
            self.activate_tab(self.active, w, cx);
        }
    }

    /// Start the reads the visible sections need.
    fn load_settings_sections(&mut self, cx: &mut Context<Self>) {
        self.survey_settings_shells(cx);
        self.open_skills(cx);
        cx.notify();
    }

    /// Whether the open dialog shows `section`, in its tab or as a search result.
    pub(crate) fn shows_setting(&self, section: Section) -> bool {
        self.settings.as_ref().is_some_and(|dialog| {
            if dialog.query.is_empty() {
                section.index().0 == self.settings_tab
            } else {
                section.answers(&dialog.query)
            }
        })
    }

    fn settings_section(&self, section: Section, scale: f32, cx: &Context<Self>) -> Div {
        match section {
            Section::Sessions => self.sessions_section(cx),
            Section::Performance => self.performance_section(cx),
            Section::Worktrees => self.worktree_section(cx),
            Section::Updates => self.update_section(cx),
            Section::Theme => self.theme_section(cx),
            Section::Interface => self.interface_section(cx),
            Section::Accent => self.accent_section(cx),
            Section::Tools => self.tools_section(scale, cx),
            Section::Limits => self.limits_section(cx),
            Section::Skills => self.skills_section(cx),
            Section::PowerShell => self.powershell_section(cx),
            Section::History => self.terminal_history_section(cx),
            Section::Remote => self.remote_section(cx),
        }
    }

    fn settings_navigation(&self, searching: bool, compact: bool, cx: &Context<Self>) -> Div {
        let p = palette();
        let tabs = SettingsTab::ALL.into_iter().flat_map(|tab| {
            let on = tab == self.settings_tab && !searching;
            let rule = tab.starts_group()
                .then(|| div().flex_none().h(px(1.)).mx(px(10.)).my(px(8.)).bg(p.sidebar_rule()).into_any_element());
            let item = div().id(tab.label()).role(Role::Tab).aria_label(tab.label()).aria_selected(on)
                .tab_index(0).cursor_pointer().flex_none().flex().items_center().gap(px(10.))
                .h(px(32.)).px(px(10.)).rounded(px(8.)).text_size(px(13.))
                .when(compact, |d| d.justify_center().px_0()
                    .tooltip(move |w, cx| Tooltip::new(tab.label()).build(w, cx)))
                .map(|d| if on { d.bg(rgb(p.selected)) } else { d.hover(|d| d.bg(wash(palette().text, 0.06))) })
                .focus_visible(|d| d.bg(rgb(palette().focus)))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |v, _, w, cx| {
                    v.settings_tab = tab;
                    if let Some(dialog) = &mut v.settings {
                        dialog.query.clear();
                        dialog.search.clone().update(cx, |search, cx| search.set_value("", w, cx));
                    }
                    v.load_settings_sections(cx);
                }))
                .child(svg().path(tab.icon()).size(px(15.)).flex_none()
                    .text_color(rgb(if on { p.text } else { p.muted })))
                .when(!compact, |d| d.child(tab.label()));
            rule.into_iter().chain([item.into_any_element()])
        });
        let folder = div().id("settings-folder").role(Role::Button).aria_label("Abrir pasta")
            .tab_index(0).cursor_pointer().flex_none().flex().items_center().justify_between()
            .h(px(32.)).px(px(10.)).rounded(px(8.)).text_size(px(13.)).text_color(rgb(p.muted))
            .when(compact, |d| d.justify_center().px_0())
            .hover(|d| d.bg(wash(palette().text, 0.06)).text_color(rgb(palette().text)))
            .focus_visible(|d| d.bg(rgb(palette().focus)))
            .tooltip(|w, cx| Tooltip::new("As preferências são salvas automaticamente nos dados do Phoenix, em AppData.").build(w, cx))
            .on_click(cx.listener(|v, _, _, cx| {
                if let Err(error) = preferences_folder(cx) {
                    v.notice = format!("Não foi possível abrir a pasta das preferências: {error:#}");
                    cx.notify();
                }
            }))
            .when(!compact, |d| d.child("Abrir pasta"))
            .child(svg().path("icons/arrow-up-right.svg").size(px(14.)).flex_none().text_color(rgb(p.muted)));
        div().flex_none().w(px(if compact { 56. } else { NAVIGATION })).h_full().min_h_0()
            .flex().flex_col().gap(px(10.)).p(px(12.))
            .bg(rgb(p.frame)).border_r_1().border_color(p.soft_line())
            // GPUI clips to the dialog's box, not its curve.
            .rounded_bl(px(RADIUS - 1.))
            .child(div().id("settings-tabs").role(Role::TabList).aria_label("Seções das preferências")
                .flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(1.)).children(tabs))
            .child(folder)
    }

    pub(crate) fn settings_overlay(&self, w: &Window, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let dialog = self.settings.as_ref()?;
        let p = palette();
        let compact = w.viewport_size().width < px(COMPACT_BELOW);
        let searching = !dialog.query.is_empty();
        let sections: Vec<Div> = Section::ALL.into_iter().filter(|&section| self.shows_setting(section))
            .map(|section| self.settings_section(section, w.scale_factor(), cx)).collect();
        let empty = sections.is_empty();
        let tab = self.settings_tab;
        let (key, label, scroll) = if searching {
            (SettingsTab::ALL.len(), "Resultados da busca", &dialog.results_scroll)
        } else {
            (tab as usize, tab.label(), &self.settings_scroll[tab as usize])
        };
        let content = div().w_full().flex().flex_col().gap(px(32.)).px(px(24.)).pt(px(4.)).pb(px(16.))
            .children(sections)
            .when(empty, |d| d.child(div().id("settings-no-results").role(Role::Status)
                .pt(px(40.)).text_center().text_color(rgb(p.muted)).child("Nenhuma preferência encontrada.")));
        // The search starts where the navigation ends; icons alone are narrower than the title.
        let header = div().flex_none().h(px(48.)).pr(px(12.)).flex().items_center()
            .border_b_1().border_color(p.soft_line())
            .child(div().flex_none().w(px(if compact { 124. } else { NAVIGATION })).pl(px(18.))
                .text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Preferências"))
            .child(div().w(px(320.)).min_w_0().child(dialog::text_field(&dialog.search, w, cx)
                .min_h(px(32.)).h(px(32.)).rounded(px(4.)).text_size(px(13.))
                .prefix(Icon::new(IconName::Search).size(px(14.)).text_color(rgb(p.muted)))))
            .child(div().flex_1().flex().justify_end().pl(px(12.)).child(div().id("settings-close").role(Role::Button).aria_label("Fechar preferências")
                .tab_index(0).cursor_pointer().size(px(28.)).flex_none().flex().items_center().justify_center()
                .rounded(px(7.))
                .hover(|d| d.bg(rgb(palette().raised))).focus_visible(|d| d.bg(rgb(palette().focus)))
                .on_click(cx.listener(|v, _, w, cx| v.close_settings(w, cx)))
                .child(svg().path("icons/x.svg").size(px(16.)).text_color(rgb(p.muted)))));
        // The workspace's own notice sits behind the scrim.
        let notice = (!self.notice.is_empty()).then(|| div().id("settings-notice").flex_none()
            .role(Role::Status).aria_label(self.notice.clone())
            .mx(px(24.)).px(px(12.)).py(px(8.)).rounded(px(8.))
            .bg(rgb(p.warning_fill)).text_color(rgb(p.warning)).child(self.notice.clone()));
        let panel = div().id("settings-dialog").role(Role::Dialog).aria_label("Preferências").tab_group()
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key != "escape" { return; }
                // The first Escape leaves the search, the next one the dialog.
                match &mut v.settings {
                    Some(dialog) if !dialog.query.is_empty() => {
                        dialog.query.clear();
                        dialog.search.clone().update(cx, |search, cx| search.set_value("", w, cx));
                        v.load_settings_sections(cx);
                    }
                    _ => v.close_settings(w, cx),
                }
                cx.stop_propagation();
            }))
            .relative().occlude().w_full().max_w(px(WIDTH)).h_full().max_h(px(HEIGHT))
            .flex().flex_col().overflow_hidden().rounded(px(RADIUS))
            .border_1().border_color(rgb(p.line)).bg(rgb(p.panel)).shadow_2xl()
            .text_color(rgb(p.text)).text_size(px(14.))
            .child(header)
            .child(div().flex_1().min_h_0().flex()
                .child(self.settings_navigation(searching, compact, cx))
                // Outside the scroll area, so scrolled content never touches the header.
                .child(div().flex_1().min_w_0().h_full().py(px(16.)).flex().flex_col().gap(px(12.)).children(notice)
                    .child(div().id(("settings-section", key)).role(Role::TabPanel).aria_label(label)
                        .relative().flex_1().min_h_0()
                        .child(div().id("settings-section-scroll").size_full()
                            .overflow_y_scroll().track_scroll(scroll).child(content))
                        .vertical_scrollbar(scroll))))
            .focus_trap("settings-scope", &dialog.focus);
        Some(div().id("settings-scrim").absolute().inset_0().occlude().flex()
            .items_center().justify_center().p_4().bg(rgba(p.scrim))
            .child(div().id("settings-outside").absolute().inset_0()
                .on_click(cx.listener(|v, _, w, cx| v.close_settings(w, cx))))
            .child(panel))
    }
}

#[cfg(test)]
mod tests {
    use super::{Section, fold};

    fn found(query: &str) -> Vec<Section> {
        let query = fold(query);
        Section::ALL.into_iter().filter(|section| section.answers(&query)).collect()
    }

    #[test]
    fn search_ignores_case_and_accents_and_needs_every_word() {
        assert_eq!(found("ICONES"), [Section::Interface]);
        assert_eq!(found("cor primária"), [Section::Accent]);
        assert_eq!(found("aparencia fonte"), [Section::Interface]);
        assert_eq!(found("powershell"), [Section::Tools, Section::PowerShell]);
        assert!(found("fonte tailscale").is_empty());
    }
}
