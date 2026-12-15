use super::{card, preference_switch};
use crate::{Phoenix,remote::Access,theme::palette,workspace::action};
use gpui::{prelude::*,*};
use gpui_kit::base::InteractiveElementExt as _;

impl Phoenix {
    pub(super) fn remote_card(&self,cx:&Context<Self>)->Div {
        let auto=self.prefs.web_auto;
        let mut panel=card("Phoenix Web", "Autorize somente dispositivos de confiança. O terminal permite executar comandos como sua conta do Windows.");
        let running=matches!(self.remote,Access::Online(_)|Access::Starting { .. });
        let label=if running {"Desativar Phoenix Web"}else{"Ativar Phoenix Web"};
        panel=panel.child(div().flex().items_center().justify_between().child(label)
            .child(preference_switch("web-toggle",label,running,palette().accent).on_click(cx.listener(move|v,_,_,cx|{
                if running { v.remote=Access::Off; }else{v.start_web(cx)}
                cx.notify();
            }))));
        panel=match &self.remote {
            Access::Off=>panel.child(if auto{"Desativado até a próxima inicialização."}else{"Desativado"}),
            Access::Starting { .. }=>panel.child("Iniciando…"),
            Access::Failed(e)=>panel.child(e.clone()),
            Access::Online(server)=>{
                let url=server.local.clone();let copy=url.clone();
                panel.child(div().flex().items_center().gap(px(10.))
                    .child(div().id("local-address").flex_1().role(Role::Status).aria_label(url.clone()).child(url.clone()))
                    .child(action("open-web","Abrir",cx.listener(move|_,_,_,cx|cx.open_url(&url))))
                    .child(action("copy-web","Copiar",cx.listener(move|_,_,_,cx|cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))))
            }
        };
        let label="Iniciar automaticamente com o Phoenix";
        panel.child(div().flex().items_center().justify_between().child(label)
            .child(preference_switch("web-auto",label,auto,palette().accent).on_click(cx.listener(move|v,_,_,cx|{
                v.prefs.web_auto=!auto;v.persist();cx.notify();
            }))))
    }
}
