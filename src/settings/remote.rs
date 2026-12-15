use super::{card, preference_switch};
use crate::{
    Phoenix, dialog,
    remote::Access,
    theme::{blend, palette},
    workspace::{action, action_button},
};
use gpui::{prelude::*, *};

fn actions() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}

fn status(label: &'static str, color: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .child(div().size(px(7.)).flex_none().rounded_full().bg(rgb(color)))
        .child(label)
}

impl Phoenix {
    fn publication(&self, server: &crate::remote::Server, cx: &Context<Self>) -> Stateful<Div> {
        let colors = palette();
        let remote = server.hub.remote.lock().unwrap();
        let mut section = div()
            .id("web-publication")
            .role(Role::Status)
            .aria_label(remote.message.clone())
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(8.))
            .border_1();
        let mut buttons = actions();
        if remote.url.is_empty() {
            section = section
                .bg(rgb(colors.warning_fill))
                .border_color(rgb(colors.warning_border))
                .child(status(
                    "Tailscale · Acesso privado pendente",
                    colors.warning,
                ));
            if let Some(link) = remote
                .message
                .split_whitespace()
                .find(|s| s.starts_with("https://login.tailscale.com/"))
            {
                let link = link.to_owned();
                section = section.child(
                    div()
                        .text_size(px(13.))
                        .child("Autorize o Serve e o HTTPS no Tailscale e tente novamente. O certificado HTTPS pode registrar o nome DNS do computador em um registro público."),
                );
                buttons = buttons.child(action(
                    "web-consent",
                    "Conferir no Tailscale",
                    cx.listener(move |_, _, _, cx| cx.open_url(&link)),
                ));
            } else {
                section = section.child(remote.message.clone());
            }
            let retry = server.hub.retry.clone();
            section.child(buttons.child(action(
                "retry-web",
                "Tentar novamente",
                cx.listener(move |_, _, _, _| {
                    let _ = retry.try_send(());
                }),
            )))
        } else {
            let url = remote.url.clone();
            let open = url.clone();
            section
                .bg(rgb(colors.panel))
                .border_color(rgb(colors.line))
                .child(
                    div()
                        .text_color(rgb(colors.git_added))
                        .child(remote.message.clone()),
                )
                .child(url.clone())
                .child(
                    buttons
                        .child(action(
                            "open-private",
                            "Abrir URL privada",
                            cx.listener(move |_, _, _, cx| cx.open_url(&open)),
                        ))
                        .child(action(
                            "copy-private",
                            "Copiar URL privada",
                            cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()))
                            }),
                        )),
                )
                .when_some(remote.qr.as_ref(), |s, qr| {
                    s.child(img(qr.clone()).size(px(176.)))
                })
        }
    }

    fn devices(&self, mut panel: Div, server: &crate::remote::Server, cx: &Context<Self>) -> Div {
        let colors = palette();
        let danger = (colors.danger_fill, 0xffffff, colors.danger_hover);
        let hub = &server.hub;
        let auth = hub.auth.lock().unwrap();
        if let Some(error) = &auth.error {
            panel = panel.child(dialog::error(error.clone()));
        }
        if let Some(p) = &auth.pending {
            let prompt = format!(
                "Confira o código {} em {} ({})",
                p.code, p.device.name, p.device.origin
            );
            let approve = (
                colors.git_added,
                colors.panel,
                blend(colors.git_added, colors.text, 22),
            );
            let mut buttons = actions();
            for (label, allow) in [("Autorizar dispositivo", true), ("Recusar", false)] {
                let code = p.code.clone();
                let h = hub.clone();
                let button = action_button(
                    label,
                    label,
                    cx.listener(move |_, _, _, cx| {
                        let h = h.clone();
                        let code = code.clone();
                        cx.background_spawn(async move { h.decide(&code, allow) })
                            .detach();
                    }),
                    if allow { approve } else { danger },
                );
                buttons =
                    buttons.child(button.when(allow, |b| b.font_weight(FontWeight::SEMIBOLD)));
            }
            panel = panel.child(
                div()
                    .id("pairing")
                    .role(Role::Status)
                    .aria_label(prompt)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(colors.git_added))
                    .bg(rgb(colors.panel))
                    .p(px(14.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Solicitação de acesso"),
                    )
                    .child(format!("{} · {}", p.device.name, p.device.origin))
                    .child(
                        actions()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(colors.muted))
                                    .child("Confira o código no dispositivo:"),
                            )
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(colors.git_added))
                                    .child(p.code.clone()),
                            ),
                    )
                    .child(buttons),
            );
        }
        if !auth.devices.is_empty() {
            panel = panel.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Dispositivos autorizados"),
            );
        }
        for (i, d) in auth.devices.iter().enumerate() {
            let id = d.id.clone();
            let h = hub.clone();
            let connection = if auth.active.contains_key(&id) {
                status("Conectado", colors.git_added)
            } else {
                status("Desconectado", colors.muted)
            };
            panel = panel.child(
                actions()
                    .justify_between()
                    .child(
                        actions()
                            .child(format!("{} · {}", d.name, &id[..8]))
                            .child(connection),
                    )
                    .child(action_button(
                        format!("revoke-{i}"),
                        "Revogar",
                        cx.listener(move |_, _, _, cx| {
                            let id = id.clone();
                            let h = h.clone();
                            cx.background_spawn(async move { h.revoke(&id) }).detach();
                        }),
                        danger,
                    )),
            );
        }
        drop(auth);
        panel.child(self.publication(server, cx))
    }

    pub(super) fn remote_card(&self, cx: &Context<Self>) -> Div {
        let auto = self.prefs.web_auto;
        let mut panel = card(
            "Phoenix Web",
            "Autorize somente dispositivos de confiança. O terminal permite executar comandos como sua conta do Windows.",
        );
        let running = matches!(self.remote, Access::Online(_) | Access::Starting { .. });
        let label = if running {
            "Desativar Phoenix Web"
        } else {
            "Ativar Phoenix Web"
        };
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(label)
                .child(
                    preference_switch("web-toggle", label, running, palette().git_added).on_click(
                        cx.listener(move |v, _, w, cx| {
                            if running {
                                v.remote = Access::Off;
                                v.discard_revoked(cx);
                            } else {
                                v.start_web(w, cx)
                            }
                            cx.notify();
                        }),
                    ),
                ),
        );
        panel = match &self.remote {
            Access::Off => panel.child(status(
                if auto {
                    "Desativado até a próxima inicialização."
                } else {
                    "Desativado"
                },
                palette().muted,
            )),
            Access::Starting { .. } => panel.child(status("Iniciando…", palette().warning)),
            Access::Failed(e) => panel.child(dialog::error(e.clone())),
            Access::Online(server) => {
                let url = server.local.clone();
                let copy = url.clone();
                let panel = panel.child(
                    actions()
                        .child(status("Servidor local ativo", palette().git_added))
                        .child(
                            div()
                                .id("local-address")
                                .flex_grow(1.)
                                .role(Role::Status)
                                .aria_label(url.clone())
                                .child(url.clone()),
                        )
                        .child(action(
                            "open-web",
                            "Abrir",
                            cx.listener(move |_, _, _, cx| cx.open_url(&url)),
                        ))
                        .child(action(
                            "copy-web",
                            "Copiar",
                            cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                            }),
                        )),
                );
                self.devices(panel, server, cx)
            }
        };
        let label = "Iniciar automaticamente com o Phoenix";
        panel.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(label)
                .child(
                    preference_switch("web-auto", label, auto, palette().accent).on_click(
                        cx.listener(move |v, _, _, cx| {
                            v.prefs.web_auto = !auto;
                            v.persist();
                            cx.notify();
                        }),
                    ),
                ),
        )
    }
}
