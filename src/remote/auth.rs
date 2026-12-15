use super::Hub;
use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, StatusCode as Code},
    middleware::Next,
    response::{IntoResponse, Response},
};
use notify::Watcher;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Weak},
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

pub fn random() -> String {
    let mut bytes = [0; 32];
    SystemRandom::new().fill(&mut bytes).expect("Windows RNG");
    hex::encode(bytes)
}
#[derive(Serialize, Deserialize)]
pub struct Device {
    // Only this authorization owns the grant. Re-pairing cannot revive a pending send.
    #[serde(skip)]
    grant: Arc<()>,
    pub id: String,
    pub name: String,
    pub origin: String,
}
pub struct Pending {
    pub device: Device,
    pub code: String,
    pub until: Instant,
    pub answer: oneshot::Sender<bool>,
}
#[derive(Default)]
pub struct Auth {
    pub pending: Option<Pending>,
    pub devices: Vec<Device>,
    pub active: HashMap<String, usize>,
    pub error: Option<String>,
    last: Option<Instant>,
    challenges: HashMap<String, Instant>,
    sessions: HashMap<String, (String, String, Instant)>,
}
pub fn directory() -> anyhow::Result<PathBuf> {
    Ok(crate::workspace::Preferences::path()?.with_file_name("web-devices"))
}
impl Hub {
    pub fn monitor(self: &Arc<Self>) -> anyhow::Result<notify::RecommendedWatcher> {
        fs::create_dir_all(&self.dir)?;
        let weak = Arc::downgrade(self);
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if !matches!(
                    event,
                    Ok(notify::Event {
                        kind: notify::EventKind::Access(_),
                        ..
                    })
                ) && let Some(h) = weak.upgrade()
                {
                    h.refresh();
                }
            })?;
        watcher.watch(&self.dir, notify::RecursiveMode::NonRecursive)?;
        Ok(watcher)
    }
    pub fn refresh(&self) {
        // Serialize snapshots, but never hold the request/UI mutex over disk I/O.
        let _refresh = self.device_refresh.lock().unwrap();
        let mut devices = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let Ok(data) = fs::read(entry.path()) else {
                    continue;
                };
                if let Ok(device) = serde_json::from_slice::<Device>(&data)
                    && device.id.len() == 64
                    && device.id.bytes().all(|b| b.is_ascii_hexdigit())
                    && entry.file_name() == device.id.as_str()
                {
                    devices.push(device)
                }
            }
        }
        let mut auth = self.auth.lock().unwrap();
        let Auth {
            sessions,
            devices: previous,
            ..
        } = &mut *auth;
        if !self.live() {
            return;
        }
        for device in &mut devices {
            if let Some(old) = previous.iter_mut().find(|d| d.id == device.id) {
                std::mem::swap(&mut device.grant, &mut old.grant);
            }
        }
        sessions.retain(|_, (id, _, _)| {
            !previous.iter().any(|d| &d.id == id) || devices.iter().any(|d| &d.id == id)
        });
        auth.devices = devices;
        drop(auth);
        self.notify();
    }
    pub fn decide(&self, code: &str, allow: bool) {
        let mut auth = self.auth.lock().unwrap();
        if auth.pending.as_ref().is_none_or(|p| p.code != code) {
            return;
        }
        let p = auth.pending.take().unwrap();
        drop(auth);
        let ok = allow
            && p.until > Instant::now()
            && !p.answer.is_closed()
            && self.live()
            && fs::create_dir_all(&self.dir)
                .and_then(|_| {
                    fs::write(self.dir.join(&p.device.id), serde_json::to_vec(&p.device)?)
                })
                .is_ok();
        self.auth.lock().unwrap().error =
            (allow && !ok).then(|| "Pedido expirado ou falha ao salvar a autorização.".into());
        if p.answer.send(ok).is_err() && ok {
            let _ = fs::remove_file(self.dir.join(&p.device.id));
        }
        self.refresh();
    }
    pub fn revoke(&self, id: &str) {
        let failed = fs::remove_file(self.dir.join(id))
            .is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound);
        self.auth.lock().unwrap().error =
            failed.then(|| "Não foi possível revogar o acesso.".into());
        self.refresh();
    }
    pub(crate) fn grant(&self, id: &str) -> Option<Weak<()>> {
        let auth = self.auth.lock().unwrap();
        auth.devices.iter().find(|d| d.id == id).map(|d| Arc::downgrade(&d.grant))
    }
    pub fn authorized(&self, id: &str) -> bool {
        self.live()
            && self
                .auth
                .lock()
                .unwrap()
                .devices
                .iter()
                .any(|device| device.id == id)
    }
}
pub(super) fn identity(h: &Hub, headers: &HeaderMap) -> Result<String, Code> {
    let key = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or(Code::UNAUTHORIZED)?;
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Code::UNAUTHORIZED);
    }
    let origin = headers.get("origin").ok_or(Code::FORBIDDEN)?;
    let auth = h.auth.lock().unwrap();
    let (device, expected, issued) = auth.sessions.get(key).ok_or(Code::UNAUTHORIZED)?;
    if expected.as_bytes() != origin.as_bytes() || issued.elapsed() > Duration::from_secs(86400) {
        return Err(Code::UNAUTHORIZED);
    }
    Ok(device.clone())
}
#[derive(Deserialize)]
pub struct Proof {
    challenge: String,
    public: String,
    signature: String,
}
pub async fn challenge(State(h): State<Arc<Hub>>) -> Result<Json<String>, Code> {
    let mut auth = h.auth.lock().unwrap();
    auth.challenges
        .retain(|_, time| time.elapsed() < Duration::from_secs(30));
    if auth.challenges.len() >= 64 {
        return Err(Code::TOO_MANY_REQUESTS);
    }
    let nonce = random();
    auth.challenges.insert(nonce.clone(), Instant::now());
    Ok(Json(nonce))
}
pub async fn session(
    State(h): State<Arc<Hub>>,
    headers: HeaderMap,
    Json(proof): Json<Proof>,
) -> Result<Json<String>, Code> {
    let origin = headers["origin"].to_str().map_err(|_| Code::FORBIDDEN)?;
    let when = h
        .auth
        .lock()
        .unwrap()
        .challenges
        .remove(&proof.challenge)
        .ok_or(Code::UNAUTHORIZED)?;
    if when.elapsed() > Duration::from_secs(30) {
        return Err(Code::UNAUTHORIZED);
    }
    let public = hex::decode(proof.public).map_err(|_| Code::BAD_REQUEST)?;
    let sig = hex::decode(proof.signature).map_err(|_| Code::BAD_REQUEST)?;
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &public)
        .verify(format!("{origin}:{}", proof.challenge).as_bytes(), &sig)
        .map_err(|_| Code::UNAUTHORIZED)?;
    let id = hex::encode(
        Sha256::new()
            .chain_update(origin)
            .chain_update(public)
            .finalize(),
    );
    let mut auth = h.auth.lock().unwrap();
    auth.sessions
        .retain(|_, (_, _, time)| time.elapsed() < Duration::from_secs(86400));
    if auth.sessions.len() >= 256 {
        let oldest = auth
            .sessions
            .iter()
            .min_by_key(|(_, (_, _, t))| *t)
            .map(|(k, _)| k.clone())
            .unwrap();
        auth.sessions.remove(&oldest);
    }
    let token = random();
    auth.sessions
        .insert(token.clone(), (id, origin.into(), Instant::now()));
    Ok(Json(token))
}
pub async fn guard(
    State(h): State<Arc<Hub>>,
    mut req: Request,
    next: Next,
) -> Result<Response, Code> {
    let headers = req.headers();
    if headers.contains_key("tailscale-funnel-request") {
        return Err(Code::FORBIDDEN);
    }
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .ok_or(Code::FORBIDDEN)?;
    let origin = headers.get("origin").and_then(|v| v.to_str().ok());
    let remote = h.remote.lock().unwrap().url.clone();
    let expected = if h.local.strip_prefix("http://") == Some(host) {
        &h.local
    } else if remote.strip_prefix("https://") == Some(host)
        && headers.contains_key("tailscale-user-login")
    {
        &remote
    } else {
        return Err(Code::FORBIDDEN);
    };
    let path = req.uri().path();
    if origin.is_some_and(|o| o != expected)
        || headers
            .get("sec-fetch-site")
            .is_some_and(|v| v == "cross-site")
    {
        return Err(Code::FORBIDDEN);
    }
    if path.starts_with("/api/") {
        if origin.is_none() {
            return Err(Code::FORBIDDEN);
        }
        if !matches!(
            path,
            "/api/v1/events" | "/api/v1/challenge" | "/api/v1/session"
        ) {
            let id = identity(&h, headers)?;
            if path != "/api/v1/pair" && !h.authorized(&id) {
                if path == "/api/v1/status"
                    && h.auth
                        .lock()
                        .unwrap()
                        .pending
                        .as_ref()
                        .is_some_and(|p| p.device.id == id)
                {
                    return Err(Code::LOCKED);
                }
                return Err(Code::UNAUTHORIZED);
            }
            req.extensions_mut().insert(id);
        }
    }
    let mut r = next.run(req).await;
    r.headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    Ok(r)
}
#[derive(Deserialize)]
pub struct Client {
    name: String,
}
pub async fn pair(
    State(h): State<Arc<Hub>>,
    axum::Extension(id): axum::Extension<String>,
    headers: HeaderMap,
    Json(client): Json<Client>,
) -> Result<Response, Code> {
    let name = client.name.trim();
    if name.is_empty() || name.len() > 64 || name.chars().any(char::is_control) {
        return Err(Code::BAD_REQUEST);
    }
    let (answer, rx) = oneshot::channel();
    let code = random()[..8].to_uppercase();
    let ttl = Duration::from_secs(90);
    {
        let mut auth = h.auth.lock().unwrap();
        if auth.pending.is_some()
            || auth
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
        {
            return Err(Code::TOO_MANY_REQUESTS);
        }
        auth.last = Some(Instant::now());
        let device = Device {
            grant: Arc::default(),
            id: id.clone(),
            name: name.to_owned(),
            origin: headers["origin"].to_str().unwrap().to_owned(),
        };
        auth.pending = Some(Pending {
            device,
            code: code.clone(),
            until: Instant::now() + ttl,
            answer,
        });
    }
    h.notify();
    let weak = Arc::downgrade(&h);
    let key = code.clone();
    tokio::spawn(async move {
        let _ = tokio::time::timeout(ttl, rx).await;
        if let Some(h) = weak.upgrade() {
            h.decide(&key, false)
        }
    });
    Ok(Json(serde_json::json!({"code":code})).into_response())
}
pub async fn status(
    State(h): State<Arc<Hub>>,
    axum::Extension(id): axum::Extension<String>,
) -> Json<serde_json::Value> {
    Json(serde_json::json!({"instance":h.instance,"id":&id[..8],"pid":std::process::id()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn concurrent_revocations_invalidate_only_the_removed_grants() {
        let dir = tempfile::tempdir().unwrap();
        let hub = Hub::new(
            String::new(),
            dir.path().to_owned(),
            async_channel::bounded(1).0,
            async_channel::bounded(1).0,
            async_channel::bounded(1).0,
        );
        let pair = |id: &str| {
            let data = serde_json::json!({"id":id,"name":"Browser","origin":"http://localhost"});
            fs::write(dir.path().join(id), data.to_string()).unwrap();
        };
        let [a, b, c] = [random(), random(), random()];
        for id in [&a, &b, &c] {
            pair(id);
        }
        hub.refresh();
        let old = hub.grant(&a).unwrap();
        let active = hub.grant(&c).unwrap();
        thread::scope(|s| {
            s.spawn(|| hub.revoke(&a));
            s.spawn(|| hub.revoke(&b));
            s.spawn(|| hub.refresh());
        });
        assert!(!hub.authorized(&a) && !hub.authorized(&b));
        assert!(hub.authorized(&c) && active.strong_count() > 0);
        pair(&a);
        hub.refresh();
        assert!(hub.authorized(&a));
        assert_eq!(old.strong_count(), 0, "re-pairing must not resume an old operation");
    }
}
