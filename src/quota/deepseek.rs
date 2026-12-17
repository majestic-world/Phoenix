//! DeepSeek balance, read with the API key Oh My Pi keeps in its login store. The key stays
//! in memory for one request to DeepSeek and is never logged, shown, saved or renewed.
use super::{
    Credits, Currency, Outcome, Reading,
    claude::{config_dir, wait},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};
use rusqlite::{Connection, OpenFlags};
use ureq::{Agent, tls::{RootCerts, TlsConfig, TlsProvider}};

pub(crate) mod peak;

#[cfg(test)]
mod tests;

const BALANCE: &str = "https://api.deepseek.com/user/balance";
/// Largest reply accepted; a real one is a few hundred bytes.
const LIMIT: usize = 64 * 1024;
/// When a throttled reply names no wait.
const THROTTLED: Duration = Duration::from_secs(15 * 60);
const SIGN_IN: &str = "Conecte o DeepSeek pelo Oh My Pi.";
const RENEW: &str = "Atualize o login do DeepSeek pelo Oh My Pi.";

/// The API key, opaque to diagnostics.
struct ApiKey(String);

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(…)")
    }
}

/// Oh My Pi's DeepSeek API key in its `agent.db`, newest first. Disabled rows and rows
/// Oh My Pi encrypted are skipped; an unreadable database yields none.
fn omp(dir: &Path) -> Option<ApiKey> {
    #[derive(Deserialize)]
    struct Stored {
        key: Option<String>,
    }
    let path = dir.join("agent.db");
    // Read-only: Oh My Pi owns the file and keeps it in WAL mode while it runs.
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(&path, flags).ok()?;
    let _ = db.busy_timeout(Duration::from_secs(1));
    let rows = db.prepare(
        "SELECT data FROM auth_credentials WHERE provider = 'deepseek' AND credential_type = 'api_key'
         AND disabled_cause IS NULL AND salt IS NULL ORDER BY updated_at DESC",
    ).and_then(|mut query| query.query_map([], |row| row.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()).ok()?;
    rows.iter().find_map(|data| {
        let stored = serde_json::from_str::<Stored>(data).ok()?;
        Some(ApiKey(stored.key.filter(|key| !key.is_empty())?))
    })
}

fn agent_dir(cwd: &Path) -> Option<PathBuf> {
    config_dir(cwd, std::env::var_os("PI_CODING_AGENT_DIR"), std::env::var_os("USERPROFILE"), ".omp\\agent")
}

/// Blocking; call on a worker.
pub(crate) fn query(cwd: &Path, cancelled: &AtomicBool) -> Outcome {
    let cancelled = || cancelled.load(Ordering::Relaxed);
    if cancelled() { return Outcome::Cancelled; }
    let Some(key) = agent_dir(cwd).and_then(|dir| omp(&dir)) else {
        return Outcome::SignedOut(Some(SIGN_IN.into()));
    };
    if cancelled() { return Outcome::Cancelled; }
    let agent: Agent = Agent::config_builder()
        .https_only(true)
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        // The key must never follow a redirect to another host.
        .max_redirects(0)
        .max_redirects_will_error(true)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .user_agent(concat!("Phoenix-IDE/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    if cancelled() { return Outcome::Cancelled; }
    let response = agent.get(BALANCE)
        .header("Authorization", &format!("Bearer {}", key.0))
        .header("Accept", "application/json")
        .call();
    drop(key);
    let mut response = match response {
        Ok(response) => response,
        Err(_) if cancelled() => return Outcome::Cancelled,
        // The error names the host at most, never the request headers.
        Err(error) => return Outcome::Failed { message: format!("Não foi possível falar com o DeepSeek: {error}"), retry_after: None },
    };
    let status = response.status().as_u16();
    if status == 429 {
        // The provider's pause applies even if the preference changed in flight.
        let retry_after = response.headers().get("retry-after").and_then(|v| v.to_str().ok());
        return interpret(status, retry_after, &[], SystemTime::now());
    }
    if cancelled() { return Outcome::Cancelled; }
    if status != 200 {
        return interpret(status, None, &[], SystemTime::now());
    }
    let body = response.body_mut().with_config().limit(LIMIT as u64 + 1).read_to_vec().unwrap_or_default();
    if cancelled() { return Outcome::Cancelled; }
    interpret(status, None, &body, SystemTime::now())
}

/// What a reply of the balance endpoint means.
fn interpret(status: u16, retry_after: Option<&str>, body: &[u8], now: SystemTime) -> Outcome {
    let failed = |message: String| Outcome::Failed { message, retry_after: None };
    match status {
        200 => {}
        401 => return Outcome::SignedOut(Some(RENEW.into())),
        429 => return Outcome::Failed {
            message: "O DeepSeek limitou as consultas de saldo.".into(),
            retry_after: Some(retry_after.and_then(|value| wait(value.trim_matches([' ', '\t']), now)).unwrap_or(THROTTLED)),
        },
        code => return failed(format!("O DeepSeek respondeu {code}.")),
    }
    let parsed = (body.len() <= LIMIT).then(|| serde_json::from_slice::<Value>(body).ok()).flatten();
    let Some(response) = parsed.as_ref().and_then(Value::as_object) else {
        return failed("Resposta inesperada do DeepSeek.".into());
    };
    let Some(balance) = response.get("balance_infos").and_then(Value::as_array)
        .and_then(|infos| infos.iter().find_map(balance_info)) else {
        return failed("Resposta inesperada do DeepSeek.".into());
    };
    Outcome::Ready(Reading { credits: Some(balance), plan: None, windows: Vec::new() })
}

fn balance_info(info: &Value) -> Option<Credits> {
    let currency = match info["currency"].as_str()? {
        "CNY" => Currency::Cny,
        "USD" => Currency::Usd,
        _ => return None,
    };
    let value = &info["total_balance"];
    let amount = value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())?;
    (amount.is_finite() && amount >= 0.).then_some(Credits::Money { amount, currency })
}
