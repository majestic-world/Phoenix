use super::terminal;
use super::{Access, Hub, auth};
use crate::attention::{Attention, Notice, Source};
use crate::chat_view::completion::WebMentions;
use crate::{
    Phoenix,
    panes::Pane,
    tabs::{Content, Tab},
};
use anyhow::{Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use axum::{
    Extension, Json,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
};
use gpui::{App, AppContext, Context, Task, Window};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};
use tokio::{sync::oneshot, time::timeout};

#[derive(Default)]
pub(super) struct Audience {
    viewers: usize,
    frame: Arc<terminal::FrameCache>,
    mentions: Arc<Mutex<WebMentions>>,
}

#[derive(Deserialize)]
pub(super) struct Request {
    instance: String,
    op: String,
    #[serde(default)]
    project: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    data: Value,
    #[serde(skip)]
    viewer: Weak<()>,
}
impl Request {
    fn reads_disk(&self) -> bool {
        matches!(self.op.as_str(), "directory" | "file" | "git" | "mentions")
    }
}
pub(super) struct Call {
    req: Request,
    id: String,
    answer: oneshot::Sender<Result<Value>>,
}
impl Hub {
    pub(crate) fn signal(&self, source: Source, notice: Notice) {
        if self.events.receiver_count() == 0 {
            return;
        }
        let mut alerts = self.alerts.lock().unwrap();
        alerts.retain(|(s, _)| *s != source);
        if alerts.len() == 128 {
            alerts.pop_front();
        }
        alerts.push_back((source, notice));
        drop(alerts);
        let _ = self.events.send(0);
    }
    fn alert(&self, source: Source) -> Option<Notice> {
        self.alerts
            .lock()
            .unwrap()
            .iter()
            .find(|(s, _)| *s == source)
            .map(|(_, a)| *a)
    }
    async fn call(&self, id: &str, req: Request) -> Result<Value> {
        ensure!(
            req.instance == self.instance && self.authorized(id),
            "Conexão expirada."
        );
        let _permit =
            if req.reads_disk() {
                Some(self.readers.clone().try_acquire_owned().map_err(|_| {
                    anyhow::anyhow!("Já há leituras em andamento. Tente novamente.")
                })?)
            } else {
                None
            };
        let (answer, rx) = oneshot::channel();
        self.calls
            .try_send(Call {
                req,
                id: id.into(),
                answer,
            })
            .map_err(|_| anyhow::anyhow!("Servidor ocupado."))?;
        timeout(Duration::from_secs(15), rx)
            .await
            .map_err(|_| anyhow::anyhow!("Resultado não confirmado. Confira a sessão."))??
    }
}
pub(super) async fn command(
    State(h): State<Arc<Hub>>,
    Extension(id): Extension<String>,
    Json(req): Json<Request>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if matches!(req.op.as_str(), "frame" | "input" | "observe" | "resize") {
        return Err((StatusCode::BAD_REQUEST, "Use a conexão do terminal.".into()));
    }
    h.call(&id, req)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::CONFLICT, e.to_string()))
}
pub(super) fn pump(
    rx: async_channel::Receiver<Call>,
    w: &mut Window,
    cx: &mut Context<Phoenix>,
) -> Task<()> {
    cx.spawn_in(w,async move|this,cx|{
        while let Ok(call)=rx.recv().await{
            if call.answer.is_closed(){continue}
            if call.req.op=="frame"{
                let source=this.update(cx,|v,_|{
                    let Access::Online(server)=&v.remote else{bail!("Acesso encerrado.")};
                    let hub = server.hub.clone();
                    let pane = v.web_terminal(&call.req)?;
                    let cache = hub.watching.lock().unwrap().get(&pane.id).map(|a|a.frame.clone());
                    let fitted = pane.mobile.as_ref().is_some_and(|m| m.owner.ptr_eq(&call.req.viewer));
                    Ok(terminal::Source::new(&pane.session,cache.unwrap_or_default(),fitted))
                });
                cx.background_spawn(async move{
                    if !call.answer.is_closed(){let _=call.answer.send((||source??.capture(&call.req.data))());}
                }).detach();continue;
            }
            if call.req.op=="icon"{
                let path=this.update(cx,|v,_|{
                    ensure!(matches!(v.remote,Access::Online(_)),"Acesso encerrado.");
                    let folder=v.web_folder(&call.req.project)?;
                    v.prefs.project_icon(&v.project_of(&folder)).ok_or_else(||anyhow::anyhow!("Projeto sem ícone próprio."))
                });
                cx.background_spawn(async move{
                    let _=call.answer.send((||Ok(json!(STANDARD.encode(std::fs::read(path??)?))))());
                }).detach();continue;
            }
            if call.req.reads_disk(){
                let context=this.update(cx,|v,cx|{
                    let Access::Online(s)=&v.remote else{bail!("Acesso encerrado.")};
                    let folder=v.web_folder(&call.req.project)?;
                    let path=folder.join(call.req.data["path"].as_str().unwrap_or_default());
                    let dirty=v.web_tabs(&folder).iter().any(|tab|matches!(&tab.content,Content::File{path:p,view,..} if p==&path&&view.read(cx).dirty()));
                    Ok((folder,dirty,s.hub.clone()))
                });
                cx.background_spawn(async move{
                    let result=(||{
                        let (folder,dirty,hub)=context??;
                        ensure!(hub.authorized(&call.id)&&!call.answer.is_closed(),"Consulta cancelada.");
                        let req=&call.req;
                        let result = if req.op == "mentions" {
                            let pane = req.target.split(':').next().unwrap().parse::<u64>()?;
                            let index = hub.watching.lock().unwrap().get(&pane)
                                .map(|a| a.mentions.clone()).ok_or_else(||anyhow::anyhow!("Sessão indisponível."))?;
                            index.lock().unwrap().search(&folder, query(&req.data)?)
                        } else {
                            let sub=hub.inspectors.lock().unwrap().get(&req.project).and_then(|s|s.upgrade());
                            if let Some(sub)=sub && (req.op=="directory"||req.op=="git"&&req.data["path"].is_null()){
                                sub.listing(&folder,&req.op,&req.data)?
                            }else{super::inspect::read(&folder,&req.op,&req.data,dirty)?}
                        };
                        ensure!(hub.authorized(&call.id),"Acesso revogado.");Ok(result)
                    })();
                    let _=call.answer.send(result);
                }).detach();
                continue;
            }
            let reply=this.update_in(cx,|v,w,cx|v.web_command(&call.req,&call.id,w,cx));
            let _=call.answer.send(reply.unwrap_or_else(|_|Err(anyhow::anyhow!("Janela indisponível."))));
        }
    })
}
fn query(data: &Value) -> Result<&str> {
    data["query"]
        .as_str()
        .filter(|s| s.len() <= 512)
        .ok_or_else(|| anyhow::anyhow!("Busca inválida ou muito longa."))
}
fn folder_id(p: &Path) -> String {
    hex::encode(&Sha256::digest(p.as_os_str().as_encoded_bytes())[..16])
}
#[derive(Serialize)]
struct Folder<'a> {
    root: String,
    name: String,
    workspace: Option<&'a str>,
    branch: Option<&'a String>,
    /// Position in the desktop rail; folders outside every project come last.
    order: usize,
    linked: bool,
    color: u32,
    /// Names the picture, so a client asks for it again only when the user picks another.
    icon: Option<&'a String>,
    pending: bool,
    sessions: Vec<Value>,
}
impl Phoenix {
    pub(crate) fn invalidate_web(&self, id: u64, _cx: &App) {
        if let Access::Online(s) = &self.remote
            && s.hub.events.receiver_count() > 0
        {
            if id != 0 {
                let watchers = s.hub.watching.lock().unwrap();
                let Some(audience) = watchers.get(&id) else {
                    return;
                };
                audience.frame.invalidate();
            }
            let _ = s.hub.events.send(id);
        }
    }
    pub(crate) fn discard_revoked(&mut self, cx: &mut Context<Self>) {
        let offline = !matches!(self.remote, Access::Online(_));
        for tab in self.tabs.iter_mut().chain(self.parked.values_mut().flat_map(|p| &mut p.items)) {
            match &mut tab.content {
                Content::Chat { view, .. } => view.update(cx, |v, cx| v.discard_revoked(cx)),
                Content::Terminal(t) => {
                    for pane in t.panes_mut() {
                        if pane.mobile.as_ref().is_some_and(|m| offline || m.owner.strong_count() == 0)
                            && let Err(e) = pane.set_mobile(None)
                        {
                            self.notice = e.to_string();
                        }
                    }
                }
                _ => {}
            }
        }
    }
    fn web_folders(&self) -> BTreeMap<&Path, (&Path, Option<&String>)> {
        let mut folders = BTreeMap::new();
        for p in &self.prefs.folders {
            folders.insert(p.as_path(), (p.as_path(), None));
            if let Some(list) = self.project_trees.get(p) {
                for t in &list.trees {
                    folders.insert(&t.folder, (p, t.branch.as_ref()));
                }
            }
        }
        for (path, tabs) in self
            .parked
            .iter()
            .map(|(p, t)| (p, &t.items))
            .chain(std::iter::once((&self.directory, &self.tabs)))
        {
            if !tabs.is_empty() {
                folders.entry(path).or_insert((path, None));
            }
        }
        folders
    }
    fn web_tabs(&self, p: &Path) -> &[Tab] {
        if p == self.directory {
            &self.tabs
        } else {
            self.parked.get(p).map_or(&[], |t| &t.items)
        }
    }
    fn web_folder(&self, key: &str) -> Result<PathBuf> {
        self.web_folders()
            .into_keys()
            .find(|p| folder_id(p) == key)
            .map(Path::to_owned)
            .ok_or_else(|| anyhow::anyhow!("Projeto indisponível."))
    }
    fn catalog(&self, hub: &Hub, cx: &App) -> Value {
        let mut items = serde_json::Map::new();
        let rail: HashMap<&Path, (usize, bool)> =
            self.rail_places().enumerate().map(|(i, (path, linked))| (path, (i, linked))).collect();
        for (p, (root, branch)) in self.web_folders() {
            let (order, linked) = rail.get(p).copied().unwrap_or((rail.len(), false));
            let mut sessions = vec![];
            for tab in self.web_tabs(p) {
                match &tab.content {
                    Content::Terminal(t) => {
                        for pane in t.panes() {
                            let notice = hub.alert(Source::Terminal(pane.id)).or(pane.unread);
                            sessions.push(json!({
                                "id": format!("{}:{}", pane.id, pane.session.generation),
                                "tab": tab.id, "name": pane.tool, "chat": false,
                                "state": if pane.session.running() { "Em execução" } else { "Encerrada" },
                                "attention": notice.map(|n| n.reason.label()),
                                "alertId": notice.map(|n| n.serial),
                            }))
                        }
                    }
                    Content::Chat {
                        tool, view, unread, ..
                    } => {
                        let chat = view.read(cx);
                        let (attention, alert_id) = if chat.needs_input() {
                            (Some(Attention::Input.label()), None)
                        } else {
                            let notice = hub.alert(Source::Chat(tab.id)).or(*unread);
                            (notice.map(|n| n.reason.label()), notice.map(|n| n.serial))
                        };
                        sessions.push(json!({
                            "id": tab.id.to_string(), "tab": tab.id, "name": tool, "chat": true,
                            "state": chat.web_state(), "attention": attention, "alertId": alert_id,
                        }))
                    }
                    _ => {}
                }
            }
            let name = self
                .prefs
                .project_names
                .get(root)
                .cloned()
                .unwrap_or_else(|| {
                    root.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                });
            items.insert(
                folder_id(p),
                json!(Folder {
                    root: folder_id(root),
                    name,
                    workspace: self.prefs.workspace_of(root),
                    branch,
                    order,
                    linked,
                    color: self.project_color(root),
                    icon: self.prefs.project_icons.get(root),
                    pending: self.prefs.pending_agents.contains_key(p),
                    sessions
                }),
            );
        }
        Value::Object(items)
    }
    fn web_terminal(&mut self, req: &Request) -> Result<&mut Pane> {
        let folder = self.web_folder(&req.project)?;
        let (pane, generation) = req
            .target
            .split_once(':')
            .ok_or_else(|| anyhow::anyhow!("Painel inválido."))?;
        let pane = pane.parse::<u64>()?;
        let generation = generation.parse::<u64>()?;
        let tabs = if self.directory == folder {
            &mut self.tabs
        } else {
            &mut self.parked.get_mut(&folder).ok_or_else(|| anyhow::anyhow!("Projeto indisponível."))?.items
        };
        tabs.iter_mut()
            .filter_map(Tab::as_terminal_mut)
            .find_map(|t| t.pane_mut(pane))
            .filter(|p| p.session.generation == generation)
            .ok_or_else(|| anyhow::anyhow!("O painel foi fechado ou substituído."))
    }
    fn web_command(
        &mut self,
        req: &Request,
        id: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        let Access::Online(s) = &self.remote else {
            bail!("Acesso encerrado.")
        };
        ensure!(
            s.hub.authorized(id) && s.hub.instance == req.instance,
            "Autorização revogada."
        );
        if req.op == "catalog" {
            return Ok(self.catalog(&s.hub, cx));
        }
        if req.op == "observe" {
            return Ok(json!(self.web_folder(&req.project)?));
        }
        let hub = s.hub.clone();
        if req.op == "input" {
            return terminal::input(&self.web_terminal(req)?.session, &req.data);
        }
        if req.op == "resize" {
            let pane = self.web_terminal(req)?;
            if terminal::resize(pane, &req.viewer, &req.data)? {
                cx.notify();
            }
            return Ok(Value::Null);
        }
        let folder = self.web_folder(&req.project)?;
        let view = |tab: &Tab| match &tab.content {
            Content::Chat { view, .. } => Some(view.clone()),
            _ => None,
        };
        let chat = self
            .web_tabs(&folder)
            .iter()
            .find(|t| t.id.to_string() == req.target)
            .and_then(view);
        if req.op == "commands" {
            let chat = chat.ok_or_else(|| anyhow::anyhow!("Aba encerrada."))?;
            return Ok(chat.read(cx).web_commands(query(&req.data)?, req.data["inline"] == true));
        }
        if req.op == "chat" {
            let chat = chat.ok_or_else(|| anyhow::anyhow!("Aba encerrada."))?;
            let grant = hub.grant(id).ok_or_else(|| anyhow::anyhow!("Autorização revogada."))?;
            return Ok(chat
                .read(cx)
                .web_page(req.data["before"].as_u64().map(|n| n as usize), &grant, cx));
        }
        let key = req.data["operation"]
            .as_str()
            .filter(|k| k.len() == 36)
            .ok_or_else(|| anyhow::anyhow!("Identificação de envio inválida."))?;
        let key = format!("{id}:{key}");
        if let Some((_, v)) = hub
            .operations
            .lock()
            .unwrap()
            .iter()
            .find(|(k, _)| k == &key)
        {
            return Ok(v.clone());
        }
        ensure!(
            req.op != "result",
            "Resultado desconhecido. Confira a sessão antes de tentar novamente."
        );
        let result = if req.op == "create" {
            ensure!(
                !self.removing_folder(&folder),
                "Aguarde a remoção da worktree."
            );
            let index = crate::TOOLS
                .iter()
                .position(|(name, _)| Some(*name) == req.data["tool"].as_str())
                .ok_or_else(|| anyhow::anyhow!("Ferramenta desconhecida."))?;
            let structured = index != 0 && req.data["chat"] == true;
            let Some(tab) = self.launch_at(index, structured, None, Some(folder.clone()), w, cx)
            else {
                bail!("Confira a pasta e o executável configurado no Phoenix.")
            };
            let created = self.web_tabs(&folder).iter().find(|t| t.id == tab).unwrap();
            if let Some(chat) = view(created) {
                let mut error = None;
                if req.data["text"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
                {
                    error = chat
                        .update(cx, |v, cx| v.web_action("initial", &req.data, id, &hub, cx))
                        .err()
                        .map(|e| e.to_string());
                }
                json!({"id":tab.to_string(),"error":error})
            } else if let Content::Terminal(t) = &created.content {
                json!({"id":format!("{}:{}",tab,t.primary().session.generation),"prepared":req.data["text"].as_str()})
            } else {
                unreachable!()
            }
        } else {
            ensure!(req.op != "initial", "Ação indisponível.");
            chat.ok_or_else(|| anyhow::anyhow!("Sessão indisponível."))?
                .update(cx, |v, cx| v.web_action(&req.op, &req.data, id, &hub, cx))?
        };
        let mut operations = hub.operations.lock().unwrap();
        if operations.len() >= 256 {
            operations.pop_front();
        }
        if result["prepared"].as_str().is_some_and(|s| !s.is_empty()) {
            // Recover an unacknowledged terminal draft only during the reconnect window.
            let service = Arc::downgrade(&hub);
            let pending = key.clone();
            let delay = cx.background_executor().timer(Duration::from_secs(90));
            cx.background_spawn(async move {
                delay.await;
                if let Some(hub) = service.upgrade()
                    && let Some((_, entry)) = hub
                        .operations
                        .lock()
                        .unwrap()
                        .iter_mut()
                        .find(|(k, _)| k == &pending)
                {
                    entry["prepared"] = Value::Null;
                }
            })
            .detach();
        }
        operations.push_back((key, result.clone()));
        Ok(result)
    }
}
struct Client {
    hub: Arc<Hub>,
    id: String,
    watch: u64,
    viewer: Arc<()>,
}
impl Client {
    fn subscribe(&mut self, target: u64) {
        if self.watch == target {
            return;
        }
        let mut watching = self.hub.watching.lock().unwrap();
        if let Some(audience) = watching.get_mut(&self.watch) {
            audience.viewers -= 1;
            if audience.viewers == 0 {
                watching.remove(&self.watch);
            }
        }
        if target != 0 {
            watching.entry(target).or_default().viewers += 1;
        }
        self.watch = target;
        self.viewer = Arc::new(());
        drop(watching);
        self.hub.notify();
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.subscribe(0);
        let mut auth = self.hub.auth.lock().unwrap();
        if let Some(n) = auth.active.get_mut(&self.id) {
            *n -= 1;
            if *n == 0 {
                auth.active.remove(&self.id);
            }
        }
        if auth.active.is_empty() {
            self.hub.alerts.lock().unwrap().clear();
        }
        drop(auth);
        self.hub.notify()
    }
}
pub(super) async fn events(
    State(h): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    ws.max_message_size(128 * 1024)
        .max_frame_size(128 * 1024)
        .on_upgrade(move |socket| connect(h, headers, socket))
}
async fn connect(h: Arc<Hub>, mut headers: HeaderMap, mut socket: WebSocket) {
    let Ok(Some(Ok(Message::Text(key)))) = timeout(Duration::from_secs(5), socket.recv()).await
    else {
        return;
    };
    let Ok(value) = format!("Bearer {key}").parse() else {
        return;
    };
    headers.insert("authorization", value);
    let Ok(id) = auth::identity(&h, &headers) else {
        return;
    };
    if !h.authorized(&id) {
        return;
    }
    let mut client = Client {
        hub: h.clone(),
        id: id.clone(),
        watch: 0,
        viewer: Arc::new(()),
    };
    *h.auth.lock().unwrap().active.entry(id.clone()).or_default() += 1;
    let mut updates = h.events.subscribe();
    h.notify();
    let mut heartbeat = tokio::time::interval(Duration::from_secs(15));
    let mut heard = Instant::now();
    let mut seq = 0u64;
    let mut last = tokio::time::Instant::now();
    let mut inspected = String::new();
    let mut subscription = None;
    loop {
        let event = tokio::select! {
            _=heartbeat.tick()=>{if heard.elapsed()>=Duration::from_secs(45){break}Message::Ping(Default::default())},
            msg=socket.recv()=>{match msg{
                Some(Ok(Message::Pong(_)))=>{heard=Instant::now();continue},
                Some(Ok(Message::Text(text)))=>{
                    let Ok(mut req)=serde_json::from_str::<Request>(&text)else{break};
                    if req.instance!=h.instance || !h.authorized(&id){break}
                    if req.op=="watch"{
                        client.subscribe(req.target.split(':').next().and_then(|s|s.parse().ok()).unwrap_or(0));
                        if inspected!=req.project{
                            inspected=req.project.clone();subscription=None;
                            if !inspected.is_empty(){
                                req.op="observe".into();
                                if let Ok(path)=h.call(&id,req).await && let Ok(path)=serde_json::from_value::<PathBuf>(path){
                                    let hub=h.clone();let key=inspected.clone();
                                    subscription=tokio::task::spawn_blocking(move||super::inspect::Subscription::open(&hub,&key,&path)).await.ok().and_then(Result::ok);
                                }
                            }
                        }
                        continue
                    }
                    if !matches!(req.op.as_str(),"frame"|"input"|"resize"){break}
                    if req.op == "resize" && (client.watch == 0 ||
                        req.target.split(':').next().and_then(|s|s.parse().ok()) != Some(client.watch)) {
                        break
                    }
                    req.viewer = Arc::downgrade(&client.viewer);
                    let op=req.op.clone();let target=req.target.clone();
                    let result=h.call(&id,req).await;
                    let reply=match result{Ok(data)=>json!({"op":op,"target":target,"data":data}),Err(e)=>json!({"op":op,"target":target,"error":e.to_string()})};
                    Message::Text(reply.to_string().into())
                }
                _=>break
            }},
            result=updates.recv()=>{
                let mut change=result.unwrap_or(0);
                let mut files=change==u64::MAX && subscription.is_some();
                if !files && change!=0 && change!=client.watch{continue}
                tokio::time::sleep_until(last+Duration::from_millis(34)).await;
                last=tokio::time::Instant::now();
                for _ in 0..128{match updates.try_recv(){
                   Ok(0)|Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_))=>change=0,
                   Ok(u64::MAX)=>files=subscription.is_some(),
                   Ok(id) if id==client.watch && change!=0=>change=id,
                   Ok(_)=>{},Err(_)=>break,
                }}
                seq+=1;
                let clients:usize=h.auth.lock().unwrap().active.values().sum();
                let viewers=h.watching.lock().unwrap().get(&client.watch).map_or(0,|a|a.viewers);
                Message::Text(json!({"seq":seq,"change":change,"clients":clients,"viewers":viewers,"files":files}).to_string().into())
            }
        };
        if !h.authorized(&id)
            || auth::identity(&h, &headers).is_err()
            || !matches!(
                timeout(Duration::from_secs(4), socket.send(event)).await,
                Ok(Ok(()))
            )
        {
            break;
        }
    }
}
