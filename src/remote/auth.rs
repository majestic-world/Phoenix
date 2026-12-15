use super::Hub;
use axum::{Json,extract::{Request,State},http::{HeaderMap,StatusCode as Code},middleware::Next,response::{Response,IntoResponse}};
use ring::rand::{SecureRandom,SystemRandom};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::HashMap,fs,path::PathBuf,sync::Arc,time::{Duration,Instant}};
use tokio::sync::oneshot;

pub fn random()->String {
    let mut bytes=[0;32];SystemRandom::new().fill(&mut bytes).expect("Windows RNG");hex::encode(bytes)
}
#[derive(Clone,Serialize,Deserialize)]
pub struct Device{pub id:String,pub name:String,pub origin:String}
pub struct Pending{pub device:Device,pub code:String,pub until:Instant,pub answer:oneshot::Sender<bool>}
#[derive(Default)]
pub struct Auth {
    pub pending:Option<Pending>,pub devices:Vec<Device>,pub active:HashMap<String,usize>,
    last:Option<Instant>,
}
pub fn directory()->anyhow::Result<PathBuf>{Ok(crate::workspace::Preferences::path()?.with_file_name("web-devices"))}
impl Hub {
    pub fn refresh(&self){
        let mut devices=Vec::new();
        if let Ok(entries)=fs::read_dir(&self.dir){
            for entry in entries.flatten(){
                let Ok(data)=fs::read(entry.path()) else{continue};
                if let Ok(device)=serde_json::from_slice::<Device>(&data) && device.id.len()==64 && device.id.bytes().all(|b|b.is_ascii_hexdigit()) && entry.file_name()==device.id.as_str(){devices.push(device)}
            }
        }
        self.auth.lock().unwrap().devices=devices;self.notify();
    }
    pub fn decide(&self,code:&str,allow:bool){
        let mut auth=self.auth.lock().unwrap();
        if auth.pending.as_ref().is_none_or(|p|p.code!=code){return}
        let p=auth.pending.take().unwrap();drop(auth);
        let ok=allow && p.until>Instant::now() && !p.answer.is_closed() && self.live() &&
            fs::create_dir_all(&self.dir).and_then(|_|fs::write(self.dir.join(&p.device.id),serde_json::to_vec(&p.device)?)).is_ok();
        if allow && !ok{self.error("Pedido expirado ou falha ao salvar a autorização.")}
        if p.answer.send(ok).is_err() && ok {let _=fs::remove_file(self.dir.join(&p.device.id));}
        self.refresh();
    }
    pub fn revoke(&self,id:&str){
        if let Err(e)=fs::remove_file(self.dir.join(id)) && e.kind()!=std::io::ErrorKind::NotFound {self.error("Não foi possível revogar o acesso.");}
        self.refresh();
    }
    pub fn authorized(&self,id:&str)->bool{self.live() && self.dir.join(id).is_file()}
}
pub(super) fn identity(headers:&HeaderMap)->Result<String,Code>{
    let key=headers.get("authorization").and_then(|h|h.to_str().ok()).and_then(|h|h.strip_prefix("Bearer ")).ok_or(Code::UNAUTHORIZED)?;
    if key.len()!=64 || !key.bytes().all(|b|b.is_ascii_hexdigit()){return Err(Code::UNAUTHORIZED)}
    let origin=headers.get("origin").ok_or(Code::FORBIDDEN)?;
    Ok(hex::encode(Sha256::new().chain_update(origin.as_bytes()).chain_update(key).finalize()))
}
pub async fn guard(State(h):State<Arc<Hub>>,mut req:Request,next:Next)->Result<Response,Code>{
    let headers=req.headers();
    let host=headers.get("host").and_then(|v|v.to_str().ok()).ok_or(Code::FORBIDDEN)?;
    let origin=headers.get("origin").and_then(|v|v.to_str().ok());
    let remote=h.remote.lock().unwrap().url.clone();
    let expected=if h.local.strip_prefix("http://")==Some(host){&h.local}
        else if remote.strip_prefix("https://")==Some(host) && headers.contains_key("tailscale-user-login"){&remote}
        else{return Err(Code::FORBIDDEN)};
    let path=req.uri().path();
    if origin.is_some_and(|o|o!=expected) || headers.get("sec-fetch-site").is_some_and(|v|v=="cross-site") {return Err(Code::FORBIDDEN)}
    if path.starts_with("/api/") {
        if origin.is_none(){return Err(Code::FORBIDDEN)}
        if path!="/api/v1/events" {
            let id=identity(headers)?;
            if path!="/api/v1/pair" && !h.authorized(&id){return Err(Code::UNAUTHORIZED)}
            req.extensions_mut().insert(id);
        }
    }
    let mut r=next.run(req).await;
    r.headers_mut().insert("cache-control","no-store".parse().unwrap());Ok(r)
}
#[derive(Deserialize)]pub struct Client{ name:String }
pub async fn pair(State(h):State<Arc<Hub>>,axum::Extension(id):axum::Extension<String>,headers:HeaderMap,Json(client):Json<Client>)->Result<Response,Code>{
    let name=client.name.trim();
    if name.is_empty()||name.len()>64||name.chars().any(char::is_control){return Err(Code::BAD_REQUEST)}
    let (answer,rx)=oneshot::channel();
    let code=random()[..8].to_uppercase();
    let ttl=Duration::from_secs(90);
    {
        let mut auth=h.auth.lock().unwrap();
        if auth.pending.is_some()||auth.last.is_some_and(|t|t.elapsed()<Duration::from_secs(3)){return Err(Code::TOO_MANY_REQUESTS)}
        auth.last=Some(Instant::now());
        let device=Device{id:id.clone(),name:name.to_owned(),origin:headers["origin"].to_str().unwrap().to_owned()};
        auth.pending=Some(Pending{device,code:code.clone(),until:Instant::now()+ttl,answer});
    }
    h.notify();
    let weak=Arc::downgrade(&h);let key=code.clone();
    tokio::spawn(async move{let _=tokio::time::timeout(ttl,rx).await;if let Some(h)=weak.upgrade(){h.decide(&key,false)}});
    Ok(Json(serde_json::json!({"code":code})).into_response())
}
pub async fn status(State(h):State<Arc<Hub>>,axum::Extension(id):axum::Extension<String>)->Json<serde_json::Value>{
    Json(serde_json::json!({"instance":h.instance,"id":&id[..8],"pid":std::process::id()}))
}
