use super::{Document, open_file, raster, svg};
use crate::files::invalid_name;
use data_url::DataUrl;
use gpui::{
    App, Asset, Context, EntityId, ImageCacheError, ImageSource, RenderImage, SharedUri, Window,
};
use percent_encoding::percent_decode_str;
use std::{
    collections::HashMap,
    future::Future,
    io::Read,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};
use ureq::{
    Agent,
    config::Config,
    http::Uri,
    tls::{RootCerts, TlsConfig, TlsProvider},
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};
use url::Url;

const MAX_IMAGES: usize = 32;
const MAX_BYTES: usize = 8 * 1024 * 1024;
const UNAVAILABLE: &str = "Imagem indisponível.";
const TOO_LARGE: &str = "A imagem excede 8 MiB para a prévia Markdown.";

type Loaded = Result<Arc<RenderImage>, ImageCacheError>;
type Used = Arc<Mutex<HashMap<SharedUri, u64>>>;

#[derive(Default)]
pub(super) struct Images {
    active: Option<(Arc<Scope>, Used)>,
}

#[derive(Hash)]
struct Scope {
    owner: EntityId,
    root: PathBuf,
    directory: PathBuf,
}

#[derive(Clone, Hash)]
struct Key {
    scope: Arc<Scope>,
    uri: SharedUri,
}

impl Images {
    pub(super) fn resolver(
        &mut self,
        root: &Path,
        document: &Path,
        revision: u64,
        window: &mut Window,
        cx: &mut Context<Document>,
    ) -> impl Fn(&SharedUri) -> ImageSource + Send + Sync + 'static {
        let directory = document
            .parent()
            .expect("documents have a parent directory");
        if self
            .active
            .as_ref()
            .is_some_and(|(scope, _)| scope.root != root || scope.directory != directory)
        {
            self.release(window, cx);
        }
        let (scope, used) = self
            .active
            .get_or_insert_with(|| {
                (
                    Arc::new(Scope {
                        owner: cx.entity_id(),
                        root: root.to_owned(),
                        directory: directory.to_owned(),
                    }),
                    Used::default(),
                )
            })
            .clone();
        move |uri| {
            let key = Key {
                scope: scope.clone(),
                uri: uri.clone(),
            };
            let used = used.clone();
            ImageSource::Custom(Arc::new(move |window, cx| {
                // Keep unchanged sources on draft edits, but let a new source reclaim a
                // slot from an older revision. Never evict and reload on the same render.
                let evicted = {
                    let mut used = used.lock().unwrap();
                    if let Some(seen) = used.get_mut(&key.uri) {
                        *seen = revision;
                        None
                    } else {
                        let evicted = if used.len() == MAX_IMAGES {
                            let Some(uri) = used
                                .iter()
                                .find_map(|(uri, &seen)| (seen != revision).then(|| uri.clone()))
                            else {
                                return Some(Err(ImageCacheError::Asset(
                                    "A prévia Markdown comporta até 32 imagens distintas.".into(),
                                )));
                            };
                            used.remove(&uri);
                            Some(uri)
                        } else {
                            None
                        };
                        used.insert(key.uri.clone(), revision);
                        evicted
                    }
                };
                if let Some(uri) = evicted {
                    release(
                        Key {
                            scope: key.scope.clone(),
                            uri,
                        },
                        window,
                        cx,
                    );
                }
                window.use_asset::<MarkdownImage>(&key, cx)
            }))
        }
    }

    pub(super) fn release(&mut self, window: &mut Window, cx: &mut App) {
        if let Some((scope, used)) = self.active.take() {
            for (uri, _) in used.lock().unwrap().drain() {
                release(
                    Key {
                        scope: scope.clone(),
                        uri,
                    },
                    window,
                    cx,
                );
            }
        }
    }
}

fn release(key: Key, window: &mut Window, cx: &mut App) {
    if let Some(Ok(image)) = cx.fetch_asset::<MarkdownImage>(&key) {
        cx.drop_image(image, Some(window));
    }
    cx.remove_asset::<MarkdownImage>(&key);
}

struct MarkdownImage;

impl Asset for MarkdownImage {
    type Source = Key;
    type Output = Loaded;

    fn load(key: Key, _: &mut App) -> impl Future<Output = Loaded> + Send + 'static {
        // Bound concurrent network reads and image decodes across all open documents.
        static SLOTS: LazyLock<(async_channel::Sender<()>, async_channel::Receiver<()>)> =
            LazyLock::new(|| {
                let (send, recv) = async_channel::bounded(4);
                for _ in 0..4 {
                    send.try_send(()).unwrap();
                }
                (send, recv)
            });
        async move {
            SLOTS.1.recv().await.unwrap();
            let result = load(&key).map_err(|message| ImageCacheError::Asset(message.into()));
            SLOTS.0.try_send(()).unwrap();
            result
        }
    }
}

fn local_path(scope: &Scope, uri: &str) -> Option<PathBuf> {
    let path = uri.split(['?', '#']).next()?;
    if path.is_empty() || path.starts_with('/') {
        return None;
    }
    let mut relative = scope.directory.strip_prefix(&scope.root).ok()?.to_owned();
    for component in path.split('/') {
        let component = percent_decode_str(component).decode_utf8().ok()?;
        match component.as_ref() {
            "" | "." => {}
            ".." if relative.pop() => {}
            name if invalid_name(name).is_none() => relative.push(name),
            _ => return None,
        }
    }
    (!relative.as_os_str().is_empty()).then(|| scope.root.join(relative))
}

fn read_image(reader: impl Read) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| UNAVAILABLE)?;
    if bytes.len() > MAX_BYTES {
        return Err(TOO_LARGE);
    }
    Ok(bytes)
}

fn load(key: &Key) -> Result<Arc<RenderImage>, &'static str> {
    let uri = key.uri.as_ref();
    let bytes = if uri
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data:"))
    {
        let url = DataUrl::process(uri).map_err(|_| UNAVAILABLE)?;
        if url.mime_type().type_ != "image" {
            return Err(UNAVAILABLE);
        }
        url.decode_to_vec().map_err(|_| UNAVAILABLE)?.0
    } else if let Ok(mut url) = Url::parse(uri) {
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(UNAVAILABLE);
        }
        url.set_fragment(None);
        static AGENT: LazyLock<Agent> = LazyLock::new(|| {
            Agent::with_parts(
                Agent::config_builder()
                    .proxy(None)
                    .tls_config(
                        TlsConfig::builder()
                            .provider(TlsProvider::NativeTls)
                            .root_certs(RootCerts::PlatformVerifier)
                            .build(),
                    )
                    .timeout_global(Some(Duration::from_secs(10)))
                    .max_redirects(4)
                    .build(),
                DefaultConnector::new(),
                PublicDns,
            )
        });
        download(&AGENT, url.as_str())?
    } else {
        let path = local_path(&key.scope, uri).ok_or(UNAVAILABLE)?;
        let file = open_file(&key.scope.root, &path)
            .map_err(|_| UNAVAILABLE)?
            .map_err(|_| UNAVAILABLE)?;
        if file.metadata().map_err(|_| UNAVAILABLE)?.len() > MAX_BYTES as u64 {
            return Err(TOO_LARGE);
        }
        read_image(file)?
    };
    match raster::decode_embedded(&bytes) {
        Some(image) => image,
        None => svg::render_embedded(std::str::from_utf8(&bytes).map_err(|_| UNAVAILABLE)?),
    }
}

fn download(agent: &Agent, url: &str) -> Result<Vec<u8>, &'static str> {
    let mut response = agent.get(url).call().map_err(|_| UNAVAILABLE)?;
    if !response.status().is_success() {
        return Err(UNAVAILABLE);
    }
    read_image(response.body_mut().as_reader())
}

#[derive(Debug)]
struct PublicDns;

impl Resolver for PublicDns {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        // Filter the actual connection addresses, including on redirects. Checking only
        // the URL's hostname would allow DNS answers to point at internal services.
        let mut public = self.empty();
        for &address in &DefaultResolver::default().resolve(uri, config, timeout)? {
            if public_ip(address.ip()) {
                public.push(address);
            }
        }
        if public.is_empty() {
            Err(ureq::Error::HostNotFound)
        } else {
            Ok(public)
        }
    }
}

fn public_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => !matches!(
            ip.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(ip) => {
            matches!(ip.segments()[0], 0x2000..=0x3fff)
                && !matches!(
                    ip.segments(),
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002 | 0x3fff, ..]
                )
        }
    }
}

#[cfg(test)]
mod tests;
