use crate::Phoenix;
mod auth;
mod bridge;
mod terminal;
mod inspect;
use bridge::Call;
mod tailscale;
use std::{sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},path::PathBuf};
use axum::{routing::post, middleware, extract::DefaultBodyLimit};
use auth::Auth;
use tailscale::Publication;

pub(crate) struct Hub {
    pub auth: Mutex<Auth>,
    pub remote: Mutex<Publication>,
    pub retry: async_channel::Sender<()>,
    instance:String,
    local:String,
    dir:PathBuf,
    changes:async_channel::Sender<()>,
    running:AtomicBool,
    calls:async_channel::Sender<Call>,
    events:tokio::sync::broadcast::Sender<u64>,
    operations:Mutex<std::collections::VecDeque<(String,serde_json::Value)>>,
}
impl Hub {
    fn live(&self)->bool{self.running.load(Ordering::Acquire)}
    fn notify(&self){let _=self.changes.try_send(());let _=self.events.send(0);}
    fn error(&self,message:&str){
        *self.remote.lock().unwrap()=Publication{message:message.into(),..Default::default()};self.notify()
    }
}
use axum::{Router, http::{StatusCode, Uri}, response::{IntoResponse,Response}};
use gpui::{AppContext, Context};
use std::{io,net::{Ipv4Addr,TcpListener},thread};
use tokio::{runtime::Builder,sync::oneshot};

#[derive(rust_embed::Embed)]
#[folder = "web/dist/"]
struct Assets;

async fn asset(uri: Uri) -> Response {
    let path=uri.path().trim_start_matches('/');
    let Some(file)=Assets::get(if path.is_empty(){"index.html"}else{path}) else {return StatusCode::NOT_FOUND.into_response()};
    ([("content-type",file.metadata.mimetype()),("cache-control","no-cache"),
      ("content-security-policy","default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'"),
      ("x-content-type-options","nosniff")],file.data).into_response()
}

#[derive(Default)]
pub(crate) enum Access {
    #[default] Off,
    Starting { _task: gpui::Task<()> },
    Failed(String),
    Online(Server),
}
pub(crate) struct Server {
    pub local: String,
    _stop: oneshot::Sender<()>,
    pub hub:Arc<Hub>,
    _refresh:Option<gpui::Task<()>>,
    _pump:Option<gpui::Task<()>>,
}
fn listen() -> io::Result<TcpListener> {
    for port in 3000..=u16::MAX {
        match TcpListener::bind((Ipv4Addr::LOCALHOST,port)) {
            Err(e) if matches!(e.kind(),io::ErrorKind::AddrInUse|io::ErrorKind::PermissionDenied)=>continue,
            other=>return other,
        }
    }
    Err(io::Error::new(io::ErrorKind::AddrNotAvailable,"Nenhuma porta disponível a partir de 3000."))
}
impl Drop for Server {
    fn drop(&mut self){self.hub.running.store(false,Ordering::Release);}
}
impl Server {
    fn open(changes:async_channel::Sender<()>,calls:async_channel::Sender<Call>) -> anyhow::Result<Self> {
        let socket=listen()?;
        let local=format!("http://{}",socket.local_addr()?);
        socket.set_nonblocking(true)?;
        let rt=Builder::new_current_thread().enable_all().build()?;
        let listener={let _guard=rt.enter();tokio::net::TcpListener::from_std(socket)?};
        let (stop,stopped)=oneshot::channel();
        let (retry,retries)=async_channel::bounded(1);
        let hub=Arc::new(Hub{operations:Default::default(),calls,events:tokio::sync::broadcast::channel(128).0,auth:Default::default(),remote:Default::default(),instance:auth::random(),local:local.clone(),dir:auth::directory()?,retry,changes,running:AtomicBool::new(true)});
        hub.refresh();
        let app=Router::new()
            .route("/api/v1/pair",post(auth::pair))
            .route("/api/v1/status",post(auth::status))
            .route("/api/v1/command",post(bridge::command))
            .route("/api/v1/events",axum::routing::get(bridge::events))
            .fallback(axum::routing::get(asset))
            .layer(DefaultBodyLimit::max(128*1024))
            .layer(middleware::from_fn_with_state(hub.clone(),auth::guard)).with_state(hub.clone());
        let supervisor=tailscale::supervise(Arc::downgrade(&hub),local.clone(),retries);
        thread::Builder::new().name("phoenix-web".into()).spawn(move||rt.block_on(async move {
            tokio::spawn(supervisor);
            tokio::select!{ _=stopped=>{}, _=axum::serve(listener,app)=>{} }
        }))?;
        Ok(Self{local,_stop:stop,hub,_refresh:None,_pump:None})
    }
}
impl Phoenix {
    pub(crate) fn start_web(&mut self,w:&mut gpui::Window,cx:&mut Context<Self>){
        let (tx,rx)=async_channel::bounded(1);
        let (calls,requests)=async_channel::bounded(64);
        let pump=bridge::pump(requests,w,cx);
        let observe=cx.observe_self(|v,cx|v.invalidate_web(0,cx));
        let open=cx.background_spawn(async move{Server::open(tx,calls)});
        let refresh=cx.spawn(async move |this,cx|{
            let _observe=observe;
            while rx.recv().await.is_ok(){
                if this.update(cx,|_,cx|cx.notify()).is_err(){break}
            }
        });
        let task=cx.spawn(async move |this,cx| {
            let result=open.await;
            let _=this.update(cx,|v,cx|{
                v.remote=match result {Ok(mut s)=>{s._refresh=Some(refresh);s._pump=Some(pump);Access::Online(s)},Err(e)=>Access::Failed(format!("Falha ao iniciar: {e}"))};
                cx.notify();
            });
        });
        self.remote=Access::Starting { _task: task };
    }
}
