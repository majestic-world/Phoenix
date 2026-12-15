use crate::Phoenix;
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
impl Server {
    fn open() -> io::Result<Self> {
        let socket=listen()?;
        let local=format!("http://{}",socket.local_addr()?);
        socket.set_nonblocking(true)?;
        let rt=Builder::new_current_thread().enable_all().build()?;
        let listener={let _guard=rt.enter();tokio::net::TcpListener::from_std(socket)?};
        let (stop,stopped)=oneshot::channel();
        let app=Router::new().fallback(axum::routing::get(asset));
        thread::Builder::new().name("phoenix-web".into()).spawn(move||rt.block_on(async move {
            tokio::select!{ _=stopped=>{}, _=axum::serve(listener,app)=>{} }
        }))?;
        Ok(Self{local,_stop:stop})
    }
}
impl Phoenix {
    pub(crate) fn start_web(&mut self,cx:&mut Context<Self>){
        let open=cx.background_spawn(async{Server::open()});
        let task=cx.spawn(async move |this,cx| {
            let result=open.await;
            let _=this.update(cx,|v,cx|{
                v.remote=match result {Ok(s)=>Access::Online(s),Err(e)=>Access::Failed(format!("Falha ao iniciar: {e}"))};
                cx.notify();
            });
        });
        self.remote=Access::Starting { _task: task };
    }
}
