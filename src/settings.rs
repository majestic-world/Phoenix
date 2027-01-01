//! Application preferences: the controls and sections of the dialog in [`page`].
pub(crate) mod fonts;
pub(crate) mod page;
pub(crate) mod skills;
mod tools;
mod remote;

use crate::{
    Phoenix, TOOLS,
    file_icons::Style as FileIconStyle,
    frame_rate::FrameRate,
    shell::{self, Family},
    theme::*,
    update_notice::Checked,
    updater::short_version,
    workspace::{self, action, primary_action, wash},
    quota::Provider,
};
use anyhow::Context as _;
use gpui::{prelude::*, *};
use gpui_kit::component::color_picker::{ColorPickerState, ColorSelect};
use page::Section;
use rfd::AsyncFileDialog;
use std::fs;

const INSTALL_URL: &str =
    "https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows";
const WINGET: &str = "winget install --id Microsoft.PowerShell --source winget";

#[derive(Clone, Copy, PartialEq)]
enum AccentPart { Fill, Label }

/// A titled part of the dialog. An empty `description` leaves the title alone.
fn section(title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title))
                .when(!description.is_empty(), |d| {
                    d.child(div().text_size(px(13.)).line_height(px(19.)).text_color(rgb(palette().muted)).child(description))
                }),
        )
}

/// Rows one under the other, with a hairline between them.
fn rows<E: IntoElement>(items: impl IntoIterator<Item = E>) -> Div {
    div().flex().flex_col().children(items.into_iter().enumerate().map(|(index, item)| {
        div().when(index > 0, |d| d.border_t_1().border_color(palette().soft_line())).child(item)
    }))
}

/// One preference: its name over an optional explanation, and its control at the right, or
/// below when they do not fit side by side.
fn row(title: impl Into<SharedString>, detail: impl Into<SharedString>, control: impl IntoElement) -> Div {
    let detail = detail.into();
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(20.))
        .gap_y(px(8.))
        .min_h(px(52.))
        .py(px(10.))
        .child(
            div()
                .flex_1()
                .min_w(px(220.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().text_size(px(14.)).child(title.into()))
                .when(!detail.is_empty(), |d| {
                    d.child(div().text_size(px(13.)).line_height(px(19.)).text_color(rgb(palette().muted)).child(detail))
                }),
        )
        .child(div().flex_none().max_w_full().child(control))
}

/// A choice among a few short options, side by side on one fill.
fn segments(id: &'static str, label: &'static str, options: impl IntoIterator<Item = Stateful<Div>>) -> Stateful<Div> {
    let p = palette();
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(label)
        .flex()
        .flex_wrap()
        .rounded(px(8.))
        .border_1()
        .border_color(p.edge())
        .bg(wash(p.text, 0.06))
        .children(options)
}

/// An option of [`segments`]; `name` is what assistive technology reads.
fn segment(id: &'static str, label: &'static str, name: &'static str, selected: bool) -> Stateful<Div> {
    let p = palette();
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_selected(selected)
        .tab_index(0)
        .cursor_pointer()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(rgb(if selected { p.text } else { p.muted }))
        .map(|d| {
            if selected { d.bg(rgb(p.selected)) } else { d.hover(|s| s.text_color(rgb(palette().text))) }
        })
        .focus_visible(|s| s.bg(rgb(palette().focus)).text_color(rgb(palette().text)))
        .child(label)
}

/// Show the folder that holds the preferences in Explorer, creating it if needed.
fn preferences_folder(cx: &mut Context<Phoenix>) -> anyhow::Result<()> {
    let path = workspace::Preferences::path()?;
    let folder = path.parent().context("caminho sem pasta")?;
    fs::create_dir_all(folder)?;
    crate::explorer::show_in_explorer(folder.to_owned(), false, cx, |v: &mut Phoenix, error, _| {
        v.notice = format!("Não foi possível abrir o Explorador: {error}");
    });
    Ok(())
}

/// A radio-style row: a disc that fills with the accent when chosen.
fn choice(
    id: &'static str,
    title: &'static str,
    detail: String,
    selected: bool,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(title)
        .aria_description(detail.clone())
        .aria_selected(selected)
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(52.))
        .py(px(10.))
        .focus_visible(|d| d.bg(rgb(palette().focus)))
        .when(enabled, |d| d.tab_index(0).cursor_pointer())
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(if selected { rgb(palette().accent) } else { wash(palette().text, 0.22) })
                .when(selected, |d| {
                    d.child(div().size(px(6.)).rounded_full().bg(rgb(palette().panel)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(if enabled { palette().text } else { palette().faint }))
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .text_color(rgb(palette().muted))
                        .child(detail),
                ),
        )
}

fn preference_switch(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    active_color: u32,
) -> Stateful<Div> {
    let p = palette();
    div().id(id).role(Role::Switch).aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .tab_index(0).cursor_pointer().p(px(3.)).rounded_full()
        .flex().items_center()
        .focus_visible(|s| s.bg(wash(palette().text, 0.25)))
        .child(div().w(px(36.)).h(px(20.)).flex_none().rounded_full().px(px(2.))
            .flex().items_center().when(on, |s| s.justify_end())
            .bg(if on { rgb(active_color) } else { wash(p.text, 0.22) })
            .child(div().size(px(16.)).rounded_full().bg(rgb(if on || p.light { p.panel } else { p.text }))))
}

impl Phoenix {
    fn survey_settings_shells(&mut self, cx: &mut Context<Self>) {
        if !self.shows_setting(Section::PowerShell)
            || self.shells.is_some()
            || self.settings_shell_survey.is_some()
        {
            return;
        }
        let task = cx.background_spawn(async { shell::survey() });
        self.settings_shell_survey = Some(cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |v, cx| {
                v.settings_shell_survey = None;
                if v.settings.is_some() {
                    v.shells = Some(found);
                    cx.notify();
                }
            });
        }));
    }

    fn sessions_section(&self, cx: &Context<Self>) -> Div {
        let modes = [("mode-terminal", "Terminal", false), ("mode-chat", "Chat", true)].map(|(id, title, chat)| {
            segment(id, title, title, self.prefs.agent_chat == chat)
                .on_click(cx.listener(move |v, _, _, cx| {
                    if v.prefs.agent_chat != chat {
                        v.prefs.agent_chat = chat;
                        v.persist();
                        cx.notify();
                    }
                }))
        });
        let resume = "Retomar sessões de agentes";
        let on = self.prefs.resume_agents;
        section("Sessões de agentes", "").child(rows([
            row(
                "Interface dos agentes",
                "Terminal é a interface original da CLI. Chat é uma conversa com controles do agente, raciocínio e ferramentas. As abas abertas não mudam.",
                segments("agent-mode", "Interface dos agentes", modes),
            ),
            row(
                resume,
                "Retoma os agentes do último projeto ao iniciar e os demais ao abrir cada projeto.",
                preference_switch("resume-agents", resume, on, palette().accent)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.prefs.resume_agents = !on;
                        if on { v.prefs.pending_agents.clear(); }
                        v.persist();
                        cx.notify();
                    })),
            ),
        ]))
    }

    fn performance_section(&self, cx: &Context<Self>) -> Div {
        let options = FrameRate::OPTIONS.map(|(rate, name)| {
            // The row's title already says what the numbers count.
            segment(name, name.trim_end_matches(" FPS"), name, self.prefs.frame_rate == rate)
                .on_click(cx.listener(move |v, _, w, cx| {
                    if v.prefs.frame_rate == rate { return; }
                    match rate.apply(w) {
                        Ok(()) => {
                            v.prefs.frame_rate = rate;
                            v.persist();
                        }
                        Err(error) => v.notice = error.into(),
                    }
                    cx.notify();
                }))
        });
        let title = "Limite de quadros por segundo";
        section("Desempenho", "").child(row(
            title,
            "O padrão é 60. Um limite menor reduz o uso da GPU. Automático segue o monitor e o modo de energia do sistema.",
            segments("frame-rate", title, options),
        ))
    }

    fn update_section(&self, cx: &Context<Self>) -> Div {
        let p = palette();
        let notice = &self.update_notice;
        let (status, tone): (String, u32) = match notice.checked() {
            _ if notice.checking() => ("Verificando no GitHub…".into(), p.muted),
            None => ("Ainda não verificado nesta sessão.".into(), p.muted),
            Some(Checked::Current) => ("Você está na versão mais recente.".into(), p.git_added),
            Some(Checked::Available(release)) => (format!("A versão {} está disponível.", short_version(&release.version)), p.accent),
            Some(Checked::Failed(reason)) => (reason.clone(), p.git_deleted),
        };
        let wait = notice.wait().as_secs_f32().ceil() as u64;
        let check: SharedString = if notice.checking() {
            "Verificando…".into()
        } else if wait > 0 {
            format!("Aguarde {wait} s").into()
        } else {
            "Verificar agora".into()
        };
        let available = matches!(notice.checked(), Some(Checked::Available(_)));
        let idle = !notice.checking() && wait == 0;
        section("Atualizações", "O Phoenix procura versões novas ao abrir. Entre duas verificações há um intervalo de 10 segundos.")
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_h(px(52.))
                    .py(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .child(format!("Versão instalada: {}", short_version(env!("CARGO_PKG_VERSION")))),
                            )
                            .child(div().id("update-status").role(Role::Status).aria_label(status.clone())
                                .text_size(px(13.)).text_color(rgb(tone)).child(status)),
                    )
                    .when(available, |row| {
                        row.child(primary_action("update-install", "Atualizar", cx.listener(|v, _, w, cx| {
                            v.install_checked_update(w, cx)
                        })))
                    })
                    .child(
                        action("update-check", check, cx.listener(|v, _, _, cx| v.check_for_update(cx)))
                            .when(!idle, |b| b.opacity(0.6).cursor_default()),
                    ),
            )
    }

    pub(crate) fn change_agent_access(
        &mut self, index: usize, enabled: bool, open_chat: bool, w: &mut Window, cx: &mut Context<Self>,
    ) {
        let (name, command) = TOOLS[index];
        match self.prefs.set_full_access(command, enabled) {
            Ok(()) if open_chat => self.launch_mode(index, true, w, cx),
            Ok(()) => {}
            Err(error) => self.notice = format!("Não foi possível salvar as permissões de {name}: {error:#}"),
        }
        cx.notify();
    }

    fn powershell_section(&self, cx: &Context<Self>) -> Div {
        let scanning = self.shells.is_none();
        let found = |family: Family| {
            self.shells
                .as_ref()
                .and_then(|all| all.iter().find(|s| s.family == family))
        };
        let effective = self
            .shells
            .as_ref()
            .and_then(|all| {
                let chosen = self.prefs.powershell.filter(|f| found(*f).is_some());
                chosen.or_else(|| all.first().map(|s| s.family))
            });
        let families = [("shell-7", Family::Core), ("shell-5", Family::Windows)].map(|(id, family)| {
            let installed = found(family);
            let detail = match installed {
                _ if scanning => "Procurando…".to_owned(),
                Some(s) if s.version.is_empty() => s.path.display().to_string(),
                Some(s) => format!("{} · {}", s.version, s.path.display()),
                None => "Não instalado".to_owned(),
            };
            let enabled = installed.is_some();
            choice(id, family.title(), detail, effective == Some(family), enabled).when(
                enabled,
                |d| {
                    d.on_click(cx.listener(move |v, _, _, cx| {
                        v.prefs.powershell = Some(family);
                        v.persist();
                        cx.notify();
                    }))
                },
            )
        });
        let mut section = section(
            "PowerShell",
            "Versão usada pelas abas de PowerShell. A escolha vale para a família: atualizações como 7.5 → 7.6 continuam funcionando sem mudar nada aqui.",
        ).child(rows(families));
        if !scanning && found(Family::Core).is_none() {
            section = section.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(14.))
                    .rounded(px(10.))
                    .bg(rgb(palette().warning_fill))
                    .child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(
                                svg()
                                    .path("icons/triangle-alert.svg")
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(rgb(palette().warning)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .text_color(rgb(palette().warning))
                                    .child("O PowerShell 7 não está instalado. Ele inicia mais rápido, tem cores, autocompletar e edição de linha melhores e é o que os agentes esperam. Instale para extrair o melhor do terminal."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(action(
                                "install-pwsh",
                                "Baixar PowerShell 7",
                                cx.listener(|_, _, _, cx| cx.open_url(INSTALL_URL)),
                            ))
                            .child(action(
                                "copy-winget",
                                "Copiar comando winget",
                                cx.listener(|v, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(WINGET.into()));
                                    v.notice = format!("Copiado: {WINGET}");
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        }
        if self.prefs.programs[0].is_some() {
            section = section.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(palette().warning))
                    .child("O executável escolhido em Agentes → Agentes e ferramentas tem prioridade sobre a família de PowerShell."),
            );
        }
        section
    }

    fn terminal_history_section(&self, cx: &Context<Self>) -> Div {
        let options = [
            ("history-1000", "1.000", "1.000 linhas", 1_000),
            ("history-5000", "5.000", "5.000 linhas", 5_000),
            ("history-10000", "10.000", "10.000 linhas", crate::session::DEFAULT_HISTORY),
            ("history-20000", "20.000", "20.000 linhas", 20_000),
        ].map(|(id, label, name, lines)| {
            segment(id, label, name, self.prefs.terminal_history == lines)
                .on_click(cx.listener(move |v, _, _, cx| {
                    if v.prefs.terminal_history != lines {
                        v.prefs.terminal_history = lines;
                        v.set_terminal_history(lines);
                        v.persist();
                        cx.notify();
                    }
                }))
        });
        // 24-byte cells: an estimate for a full history at 200 columns.
        let megabytes = (self.prefs.terminal_history * 200 * 24).div_ceil(1_000_000);
        section(
            "Histórico do terminal",
            "Menos linhas usam menos memória e deixam o redimensionamento mais leve. A escolha vale também para as abas já abertas; ao reduzir, as linhas mais antigas são descartadas.",
        ).child(row(
            "Linhas guardadas para rolar de volta",
            format!("O padrão é 10.000. A escolha atual usa até ~{megabytes} MB por terminal cheio com 200 colunas."),
            segments("terminal-history", "Histórico do terminal", options),
        ))
    }

    fn limits_section(&self, cx: &Context<Self>) -> Div {
        let providers = [
            (Provider::Claude, self.prefs.claude_limits,
                "Usa o login do Claude Code (ou o do Oh My Pi, se ele vencer) e consulta api.anthropic.com a cada 15 minutos com a janela ativa."),
            (Provider::Codex, self.prefs.codex_limits,
                "Abre o Codex CLI por alguns segundos e pergunta os limites com o login do ChatGPT."),
            (Provider::DeepSeek, self.prefs.deepseek_limits,
                "Usa a chave que o Oh My Pi guarda e consulta api.deepseek.com para mostrar o saldo da conta."),
        ].into_iter().enumerate().map(|(index, (provider, on, detail))| {
            let label = format!("Consultar limites do {}", provider.name());
            row(label.clone(), detail, preference_switch(("limits-provider", index), label, on, palette().accent)
                .on_click(cx.listener(move |v, _, _, cx| v.set_limits(provider, !on, cx))))
        });
        section(
            "Limites de uso",
            "Mostra no rodapé quanto do plano de cada agente já foi usado e quando a janela renova. Desligar interrompe as consultas e apaga os dados guardados do provedor.",
        )
        .child(rows(providers))
    }

    fn worktree_section(&self, cx: &Context<Self>) -> Div {
        let base = self.prefs.worktree_base();
        let custom = self.prefs.worktree_root.is_some();
        section(
            "Worktrees",
            "Pasta onde novas worktrees são criadas, como <pasta>\\<projeto>\\<nome>. Cada worktree ainda pode ir para outro lugar na hora de criar.",
        )
        .child(row(
            if custom { "Pasta das worktrees" } else { "Pasta das worktrees (padrão)" },
            base.display().to_string(),
            div()
                .flex()
                .gap(px(8.))
                .child(action(
                    "worktree-root",
                    "Escolher pasta…",
                    cx.listener(|_, _, w, cx| {
                        let picker = AsyncFileDialog::new()
                            .set_parent(w)
                            .set_title("Pasta das novas worktrees");
                        cx.spawn(async move |this, cx| {
                            if let Some(folder) = picker.pick_folder().await {
                                let _ = this.update(cx, |v, cx| {
                                    v.prefs.worktree_root = Some(folder.path().to_path_buf());
                                    v.persist();
                                    cx.notify();
                                });
                            }
                        })
                        .detach();
                    }),
                ))
                .when(custom, |d| {
                    d.child(action(
                        "worktree-root-reset",
                        "Restaurar padrão",
                        cx.listener(|v, _, _, cx| {
                            v.prefs.worktree_root = None;
                            v.persist();
                            cx.notify();
                        }),
                    ))
                }),
        ))
    }

    fn sync_accent_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let colors = [
            self.prefs.primary_color.unwrap_or_else(|| rgb(self.prefs.theme.colors().primary)),
            self.prefs.primary_button_text.unwrap_or_else(|| rgb(palette().button_text())),
        ];
        if let Some(pickers) = &self.accent_pickers {
            for (picker, color) in pickers.iter().zip(colors) {
                picker.update(cx, |picker, cx| {
                    picker.set_open(false, cx);
                    picker.set_value(color, window, cx);
                });
            }
        } else {
            self.accent_pickers = Some(colors.map(|color| cx.new(|cx| {
                ColorPickerState::new(window, cx).default_value(color)
            })));
        }
    }

    fn set_accent_part(&mut self, part: AccentPart, value: Option<Rgba>, window: &mut Window, cx: &mut Context<Self>) {
        let old_auto: Hsla = rgb(palette().primary_foreground).into();
        let slot = match part {
            AccentPart::Fill => &mut self.prefs.primary_color,
            AccentPart::Label => &mut self.prefs.primary_button_text,
        };
        if *slot != value {
            *slot = value;
            self.prefs.apply_appearance(cx);
            self.persist();
        }
        if let Some([fill, label]) = &self.accent_pickers {
            let update = |picker: &Entity<ColorPickerState>, color, w: &mut Window, cx: &mut Context<Self>| {
                picker.update(cx, |s, cx| s.set_value(color, w, cx));
            };
            if part == AccentPart::Fill {
                update(fill, value.unwrap_or_else(|| rgb(palette().primary)), window, cx);
            }
            // A fill change updates the automatic swatch, but never overwrites
            // a different label color the user has picked and not yet applied.
            if part == AccentPart::Label || (self.prefs.primary_button_text.is_none()
                && label.read(cx).value() == Some(old_auto)) {
                update(label, self.prefs.primary_button_text.unwrap_or_else(|| rgb(palette().button_text())), window, cx);
            }
        }
        cx.notify();
    }

    fn accent_section(&self, cx: &Context<Self>) -> Div {
        let color = |part, picker: &Entity<ColorPickerState>, name, apply_id, apply_label, reset_id, reset_label| {
            let picker = picker.clone();
            div().flex().flex_wrap().items_center().gap(px(8.))
                .child(div().w(px(140.)).child(
                    ColorSelect::new(&picker).accessibility_label(name)))
                .child(primary_action(apply_id, apply_label, cx.listener(move |v, _, w, cx| {
                    if let Some(color) = picker.read(cx).value() {
                        v.set_accent_part(part, Some(color.into()), w, cx);
                    }
                })))
                .child(action(reset_id, reset_label, cx.listener(move |v, _, w, cx| {
                    v.set_accent_part(part, None, w, cx);
                })))
        };
        section("Cor primária", "A cor escolhida acompanha você ao trocar de tema.")
            .children(self.accent_pickers.as_ref().map(|[fill, label]| rows([
                row("Botões e destaques", "", color(AccentPart::Fill, fill, "Escolher cor primária",
                    "apply-accent", "Aplicar cor", "reset-accent", "Restaurar original")),
                row("Texto dos botões primários", "", color(AccentPart::Label, label, "Escolher cor do texto dos botões primários",
                    "apply-button-text", "Aplicar ao texto", "reset-button-text", "Usar automático")),
            ])))
    }

    fn interface_section(&self, cx: &Context<Self>) -> Div {
        let styles = [
            ("icons-by-type", "Por tipo", "Por tipo (padrão)", FileIconStyle::ByType),
            ("icons-classic", "Clássico", "Clássico", FileIconStyle::Classic),
        ].map(|(id, label, name, style)| {
            segment(id, label, name, self.prefs.file_icon_style == style)
                .on_click(cx.listener(move |v, _, window, cx| {
                    if v.prefs.file_icon_style != style {
                        v.prefs.file_icon_style = style;
                        cx.set_global(style);
                        v.persist();
                        window.refresh();
                        cx.notify();
                    }
                }))
        });
        let icons = "Ícones de arquivos e pastas";
        section("Interface", "").child(rows([
            row(icons, "Coloridos conforme o nome ou a extensão, ou só em contorno. Vale para a árvore, as abas de arquivos e o painel Git.",
                segments("file-icons", icons, styles)),
            self.font_row(cx),
        ]))
    }

    fn theme_section(&self, cx: &Context<Self>) -> Div {
        let tiles = AppearanceTheme::ALL.into_iter().enumerate().map(|(index, theme)| {
            let selected = theme == self.prefs.theme;
            let [frame, panel, accent, muted] = theme.preview();
            let stroke = |width, color| div().w(relative(width)).h(px(3.)).rounded_full().bg(rgb(color));
            div()
                .id(("appearance-theme", index))
                .role(Role::RadioButton).aria_label(theme.name()).aria_selected(selected)
                .tab_index(0).cursor_pointer().flex().flex_col().flex_grow(1.)
                .flex_basis(relative(0.30)).min_w(px(126.))
                .p(px(6.)).gap(px(4.)).rounded(px(10.)).border_1().border_color(palette().edge())
                .bg(rgb(if selected { palette().selected } else { palette().raised }))
                .hover(|s| s.bg(rgb(palette().selected)))
                .focus_visible(|s| s.bg(rgb(palette().focus)))
                .child(div().flex().h(px(46.)).gap(px(5.)).p(px(5.)).rounded(px(8.)).bg(rgb(frame))
                    .child(div().w(px(25.)).rounded(px(3.)).bg(rgb(panel)).p(px(4.))
                        .child(stroke(0.75, muted)))
                    .child(div().flex_1().flex().flex_col().justify_center().gap(px(4.))
                        .rounded(px(3.)).px(px(8.)).bg(rgb(panel))
                        .child(stroke(0.64, accent)).child(stroke(0.80, muted))
                        .child(stroke(0.43, muted))))
                .child(div().flex().items_center().justify_between()
                    .px(px(4.)).py(px(3.)).text_size(px(13.))
                    .child(theme.name())
                    .when(selected, |d| d.child(svg().path("icons/check.svg")
                        .size(px(14.)).flex_none().text_color(rgb(palette().accent)))))
                .on_click(cx.listener(move |view, _, w, cx| {
                    if view.prefs.theme != theme {
                        view.prefs.theme = theme;
                        view.prefs.apply_appearance(cx);
                        view.sync_accent_picker(w, cx);
                        view.persist();
                        cx.notify();
                    }
                }))
        });
        section("Tema", "Paleta da janela, dos painéis e do terminal.").child(
            div().flex().flex_wrap().gap(px(8.)).children(tiles),
        )
    }
}
