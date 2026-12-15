use super::Hub;
use crate::chat::{process::Job, spawn_resolved_agent};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    fs::File,
    io::{BufRead, BufReader, Cursor},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Weak},
    thread,
    time::Duration,
};
use tokio::process::Command;

#[derive(Default)]
pub struct Publication {
    pub url: String,
    pub message: String,
    pub qr: Option<Arc<gpui::Image>>,
}
fn executable() -> Result<PathBuf> {
    ensure!(
        std::env::var_os("PHOENIX_WEB_LOCAL_ONLY").as_deref() != Some(std::ffi::OsStr::new("1")),
        "Somente acesso local (PHOENIX_WEB_LOCAL_ONLY)."
    );
    let installed =
        PathBuf::from(std::env::var_os("ProgramFiles").context("Program Files indisponível")?)
            .join("Tailscale/tailscale.exe");
    if installed.is_file() {
        return Ok(installed);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("tailscale.exe"))
        .find(|p| p.is_file())
        .context("Instale o Tailscale e conecte-se à rede privada.")
}
async fn query(exe: &Path, args: &[&str]) -> Result<Value> {
    let mut command = std::process::Command::new(exe);
    command
        .args(args)
        .creation_flags(0x08000000)
        .stdin(Stdio::null());
    let out = tokio::time::timeout(
        Duration::from_secs(8),
        Command::from(command).kill_on_drop(true).output(),
    )
    .await
    .context("O Tailscale não respondeu.")??;
    ensure!(
        out.status.success(),
        "Verifique a conexão e as permissões do Tailscale."
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}
fn qr(url: &str) -> Result<Arc<gpui::Image>> {
    let code = qrcode::QrCode::new(url)?
        .render::<image::Luma<u8>>()
        .min_dimensions(256, 256)
        .build();
    let mut png = Cursor::new(Vec::new());
    code.write_to(&mut png, image::ImageFormat::Png)?;
    Ok(Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        png.into_inner(),
    )))
}
fn observe(stream: File, tx: async_channel::Sender<String>) {
    thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let _ = tx.try_send(line);
        }
    });
}
// Foreground Serve entries disappear when their CLI session closes. The daemon
// reports these separately from persistent routes and named services.
fn routes(config: &Value) -> impl Iterator<Item = &Value> {
    std::iter::once(config).chain(
        ["Foreground", "Services"]
            .into_iter()
            .flat_map(|key| config[key].as_object().into_iter().flat_map(|m| m.values())),
    )
}
fn reserved(config: &Value, port: &str) -> bool {
    routes(config).any(|c| {
        c["TCP"].get(port).is_some()
            || ["Web", "AllowFunnel"].iter().any(|key| {
                c[*key].as_object().is_some_and(|m| {
                    m.keys()
                        .any(|addr| addr.rsplit_once(':').is_some_and(|(_, p)| p == port))
                })
            })
    })
}
fn private_route(config: &Value, key: &str, local: &str) -> bool {
    !routes(config).any(|c| c["AllowFunnel"][key] == true)
        && routes(config).any(|c| {
            c["Web"][key]["Handlers"]["/"]["Proxy"]
                .as_str()
                .is_some_and(|s| s.trim_end_matches('/') == local)
        })
}
pub(super) async fn destinations() -> std::collections::HashSet<u16> {
    let mut ports = std::collections::HashSet::new();
    if let Ok(exe) = executable()
        && let Ok(config) = query(&exe, &["serve", "status", "--json"]).await
    {
        for c in routes(&config) {
            let proxies = c["Web"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .flat_map(|w| w["Handlers"].as_object())
                .flat_map(|m| m.values())
                .filter_map(|r| r["Proxy"].as_str());
            let tcp = c["TCP"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .filter_map(|r| r["TCPForward"].as_str());
            for target in proxies.chain(tcp) {
                let target = target.split_once("://").map_or(target, |(_, s)| s);
                if let Some((_, p)) = target.split('/').next().and_then(|s| s.rsplit_once(':'))
                    && let Ok(port) = p.parse::<u16>()
                {
                    ports.insert(port);
                }
            }
        }
    }
    ports
}
async fn publish(h: Weak<Hub>, local: String) -> Result<()> {
    let exe = executable()?;
    let state = query(&exe, &["status", "--json"]).await?;
    ensure!(
        state["BackendState"] == "Running",
        "Conecte o Tailscale e tente novamente."
    );
    let dns = state["Self"]["DNSName"]
        .as_str()
        .context("Ative MagicDNS na rede Tailscale.")?
        .trim_end_matches('.');
    ensure!(!dns.is_empty(), "Ative MagicDNS e HTTPS na rede Tailscale.");
    let dir = serve_dir(&h)?;
    std::fs::create_dir_all(&dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("serve.lock"))?;
    lock.try_lock()
        .context("Outra instância está iniciando o Serve.")?;
    let config = query(&exe, &["serve", "status", "--json"]).await?;
    let current = config.to_string();
    ensure!(
        !current.contains(&local),
        "Outro serviço já encaminha esta porta. Confira o Tailscale Serve antes de tentar novamente."
    );
    let preferred = std::fs::read_to_string(dir.join("https")).unwrap_or_default();
    let ports = ["443", "8443", "10000", "8444", "8445"];
    let port = std::iter::once(preferred.as_str())
        .chain(ports)
        .find(|p| ports.contains(p) && !reserved(&config, p))
        .context("As portas HTTPS já estão em uso. Os serviços existentes foram preservados.")?;
    let url = if port == "443" {
        format!("https://{dns}")
    } else {
        format!("https://{dns}:{port}")
    };
    let job = Job::new()?;
    let child = spawn_resolved_agent(
        ["serve", &format!("--https={port}"), &local],
        &exe,
        &dir,
        &job,
        || false,
    )?;
    let (tx, rx) = async_channel::bounded(24);
    observe(child.stdout, tx.clone());
    observe(child.stderr, tx);
    let mut announced = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while let Ok(line) = tokio::time::timeout_at(deadline, rx.recv())
        .await
        .context("Confira o consentimento para HTTPS no Tailscale e tente novamente.")?
    {
        if let Some(link) = line
            .split_whitespace()
            .find(|s| s.starts_with("https://login.tailscale.com/"))
        {
            bail!("Autorize o Serve e HTTPS e tente novamente: {link}")
        }
        if line
            .split_whitespace()
            .any(|s| s.trim_end_matches('/') == url)
        {
            announced = true
        }
        if announced && line.contains(&local) {
            break;
        }
    }
    ensure!(
        announced,
        "Não foi possível publicar. Confira Serve, MagicDNS e certificados HTTPS."
    );
    let live = query(&exe, &["serve", "status", "--json"]).await?;
    let key = format!("{dns}:{port}");
    ensure!(
        private_route(&live, &key, &local),
        "Não foi possível confirmar a rota privada do Serve."
    );
    let last = std::fs::read_to_string(dir.join("url")).unwrap_or_default();
    let message = if !last.is_empty() && last != url {
        "O endereço privado mudou. Use a nova URL e refaça o pareamento ou a instalação se necessário."
    } else {
        "Tailscale conectado"
    };
    let _ = std::fs::write(dir.join("url"), &url);
    let _ = std::fs::write(dir.join("https"), port);
    drop(lock);
    if let Some(h) = h.upgrade() {
        *h.remote.lock().unwrap() = Publication {
            qr: Some(qr(&url)?),
            url,
            message: message.into(),
        };
        h.notify();
    }
    while rx.recv().await.is_ok() {}
    drop(job);
    bail!("O Tailscale Serve foi interrompido. Confira a rede e tente novamente.")
}
fn serve_dir(h: &Weak<Hub>) -> Result<PathBuf> {
    Ok(h.upgrade()
        .context("Servidor interrompido")?
        .dir
        .with_file_name("web-serve"))
}
pub async fn supervise(h: Weak<Hub>, local: String, retry: async_channel::Receiver<()>) {
    loop {
        if let Some(h) = h.upgrade() {
            h.error("Conectando ao Tailscale…")
        } else {
            return;
        }
        if let Err(e) = publish(h.clone(), local.clone()).await
            && let Some(h) = h.upgrade()
        {
            h.error(&format!("{e:#}"));
        }
        if retry.recv().await.is_err() {
            return;
        }
    }
}
