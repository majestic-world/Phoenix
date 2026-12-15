use super::{card, preference_switch};
use crate::{Phoenix, remote::Access, theme::palette, workspace::action};
use gpui::{prelude::*, *};

impl Phoenix {
    fn devices(&self, mut panel: Div, server: &crate::remote::Server, cx: &Context<Self>) -> Div {
        let hub = &server.hub;
        let remote = hub.remote.lock().unwrap();
        panel = panel.child(
            div()
                .id("web-publication")
                .role(Role::Status)
                .aria_label(remote.message.clone())
                .child(remote.message.clone()),
        );
        if let Some(link) = remote
            .message
            .split_whitespace()
            .find(|s| s.starts_with("https://login.tailscale.com/"))
        {
            let link = link.to_owned();
            panel=panel.child("Certificados HTTPS podem registrar o nome DNS da máquina em um registro público. Confira a autorização antes de continuar.")
                .child(action("web-consent","Conferir no Tailscale",cx.listener(move|_,_,_,cx|cx.open_url(&link))));
        }
        if remote.url.is_empty() {
            let retry = hub.retry.clone();
            panel = panel.child(action(
                "retry-web",
                "Tentar novamente",
                cx.listener(move |_, _, _, _| {
                    let _ = retry.try_send(());
                }),
            ));
        } else {
            let url = remote.url.clone();
            let open = url.clone();
            panel = panel
                .child(url.clone())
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
                ));
            if let Some(qr) = &remote.qr {
                panel = panel.child(img(qr.clone()).size(px(176.)));
            }
        }
        let auth = hub.auth.lock().unwrap();
        if let Some(error) = &auth.error {
            panel = panel.child(error.clone())
        }
        if let Some(p) = &auth.pending {
            let prompt = format!(
                "Confira o código {} em {} ({})",
                p.code, p.device.name, p.device.origin
            );
            panel = panel.child(
                div()
                    .id("pairing")
                    .role(Role::Status)
                    .aria_label(prompt.clone())
                    .child(prompt),
            );
            for (label, allow) in [("Autorizar dispositivo", true), ("Recusar", false)] {
                let code = p.code.clone();
                let h = hub.clone();
                panel = panel.child(action(
                    label,
                    label,
                    cx.listener(move |_, _, _, cx| {
                        let h = h.clone();
                        let code = code.clone();
                        cx.background_spawn(async move { h.decide(&code, allow) })
                            .detach();
                    }),
                ));
            }
        }
        for (i, d) in auth.devices.iter().enumerate() {
            let id = d.id.clone();
            let h = hub.clone();
            let status = if auth.active.contains_key(&id) {
                "Conectado"
            } else {
                "Desconectado"
            };
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(format!("{} · {} · {status}", d.name, &id[..8]))
                    .child(action(
                        format!("revoke-{i}"),
                        "Revogar",
                        cx.listener(move |_, _, _, cx| {
                            let id = id.clone();
                            let h = h.clone();
                            cx.background_spawn(async move { h.revoke(&id) }).detach();
                        }),
                    )),
            );
        }
        panel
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
                    preference_switch("web-toggle", label, running, palette().accent).on_click(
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
            Access::Off => panel.child(if auto {
                "Desativado até a próxima inicialização."
            } else {
                "Desativado"
            }),
            Access::Starting { .. } => panel.child("Iniciando…"),
            Access::Failed(e) => panel.child(e.clone()),
            Access::Online(server) => {
                let url = server.local.clone();
                let copy = url.clone();
                let panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .id("local-address")
                                .flex_1()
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
