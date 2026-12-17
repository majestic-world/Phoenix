use super::*;
use crate::quota::{Credits, Currency, Outcome, Reading};
use serde_json::{Value, json};
use std::{fs, time::{Duration, SystemTime}};

/// 2026-12-10 10:30:00 UTC.
const NOW: u64 = 1_796_898_600;

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn the_balance_reply_reads_the_total_balance_and_its_currency() {
    let body = json!({
        "is_available": true,
        "balance_infos": [{
            "currency": "CNY",
            "total_balance": "110.00",
            "granted_balance": "10.00",
            "topped_up_balance": "100.00"
        }]
    }).to_string();
    assert_eq!(interpret(200, None, body.as_bytes(), at(NOW)), Outcome::Ready(Reading {
        credits: Some(Credits::Money { amount: 110., currency: Currency::Cny }),
        plan: None,
        windows: Vec::new(),
    }));
    let usd = json!({"is_available": true, "balance_infos": [{"currency": "USD", "total_balance": "12.5"}]}).to_string();
    assert_eq!(interpret(200, None, usd.as_bytes(), at(NOW)), Outcome::Ready(Reading {
        credits: Some(Credits::Money { amount: 12.5, currency: Currency::Usd }),
        plan: None,
        windows: Vec::new(),
    }));
    let zero = json!({"is_available": false, "balance_infos": [{"currency": "USD", "total_balance": "0.00"}]}).to_string();
    assert_eq!(interpret(200, None, zero.as_bytes(), at(NOW)), Outcome::Ready(Reading {
        credits: Some(Credits::Money { amount: 0., currency: Currency::Usd }),
        plan: None,
        windows: Vec::new(),
    }));
}

#[test]
fn balance_labels_use_the_currency_and_brazilian_decimal_comma() {
    for (amount, currency, label) in [
        (110., Currency::Cny, "¥ 110,00"),
        (0., Currency::Usd, "US$ 0,00"),
        (12.5, Currency::Usd, "US$ 12,50"),
        (1234.5, Currency::Usd, "US$ 1.234,50"),
    ] {
        assert_eq!(Credits::Money { amount, currency }.label(), label);
    }
}

#[test]
fn malformed_or_foreign_balances_are_failures_not_zero_balances() {
    for body in [
        json!({"balance_infos": []}),
        json!({"is_available": true}),
        json!({"balance_infos": [{"currency": "EUR", "total_balance": "10.00"}]}),
        json!({"balance_infos": [{"currency": "USD", "total_balance": "abc"}]}),
        json!({"balance_infos": [{"currency": "USD", "total_balance": "-1"}]}),
        json!({"balance_infos": "nope"}),
    ] {
        let body = body.to_string();
        assert!(matches!(interpret(200, None, body.as_bytes(), at(NOW)), Outcome::Failed { .. }), "{body}");
    }
    assert!(matches!(interpret(200, None, b"<html>", at(NOW)), Outcome::Failed { .. }));
    assert!(matches!(interpret(200, None, &vec![b' '; LIMIT + 1], at(NOW)), Outcome::Failed { .. }),
        "an oversized body is refused");
}

#[test]
fn refusals_map_to_states_and_honour_the_requested_wait() {
    let now = at(NOW);
    assert!(matches!(interpret(401, None, b"", now), Outcome::SignedOut(Some(_))));
    for (header, wait) in [
        (Some("120"), 120),
        (Some("Thu, 10 Dec 2026 11:00:00 GMT"), 30 * 60),
        (Some("Thu, 10 Dec 2026 10:00:00 GMT"), 0),
        (None, 15 * 60),
        (Some("soon"), 15 * 60),
    ] {
        let Outcome::Failed { retry_after, .. } = interpret(429, header, b"", now) else { panic!("429 must fail") };
        assert_eq!(retry_after, Some(Duration::from_secs(wait)), "{header:?}");
    }
    assert!(matches!(interpret(500, None, b"", now), Outcome::Failed { retry_after: None, .. }));
}

#[test]
fn peak_hours_follow_beijing_weekday_windows_regardless_of_utc_date() {
    let phase = |seconds: u64| {
        let phase = peak::Phase::at(at(seconds));
        (phase.peak, phase.changes_at.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs())
    };
    for (utc, expected) in [
        // Monday 2026-12-14, Beijing 08:59 -> Monday 09:00 (01:00 UTC).
        (1797209940, (false, 1797210000)),
        // Beijing 09:00–12:00 is 01:00–04:00 UTC.
        (1797210000, (true, 1797220800)),
        (1797220799, (true, 1797220800)),
        // Beijing 12:00–14:00 is 04:00–06:00 UTC.
        (1797220800, (false, 1797228000)),
        // Beijing 14:00–18:00 is 06:00–10:00 UTC.
        (1797228000, (true, 1797242400)),
        // Beijing 18:00 -> next weekday window at Tuesday 09:00 (01:00 UTC).
        (1797242400, (false, 1797296400)),
        // Thursday 10:30 UTC is Thursday 18:30 in Beijing -> Friday 01:00 UTC.
        (1796898600, (false, 1796950800)),
        // Friday 18:00 Beijing -> Monday 09:00 Beijing.
        (1797588000, (false, 1797814800)),
        // Friday 23:00 UTC is Saturday 07:00 in Beijing -> Monday 09:00 Beijing.
        (1797634800, (false, 1797814800)),
        // Saturday 09:00 Beijing (01:00 UTC) -> Monday 09:00 Beijing.
        (1797642000, (false, 1797814800)),
    ] {
        assert_eq!(phase(utc), expected, "{utc}");
    }
}

#[test]
fn the_oh_my_pi_deepseek_key_is_its_usable_api_key_row_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    assert!(omp(dir.path()).is_none(), "no database");
    let db = rusqlite::Connection::open(dir.path().join("agent.db")).unwrap();
    db.execute_batch("CREATE TABLE auth_credentials (id INTEGER PRIMARY KEY, provider TEXT NOT NULL,
        credential_type TEXT NOT NULL, data TEXT NOT NULL, disabled_cause TEXT, identity_key TEXT,
        created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, salt TEXT);").unwrap();
    let row = |provider: &str, kind: &str, data: Value, disabled: Option<&str>, salt: Option<&str>, updated: i64| {
        db.execute("INSERT INTO auth_credentials (provider, credential_type, data, disabled_cause, created_at, updated_at, salt)
            VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)", rusqlite::params![provider, kind, data.to_string(), disabled, updated, salt]).unwrap();
    };
    let login = |key: &str| json!({"key": key, "source": "login"});
    row("deepseek", "api_key", login("older"), None, None, 1);
    row("deepseek", "api_key", login("newer"), None, None, 2);
    row("deepseek", "api_key", login("disabled"), Some("revoked"), None, 3);
    row("deepseek", "api_key", login("encrypted"), None, Some("salt"), 4);
    row("deepseek", "oauth", login("oauth"), None, None, 5);
    row("openai-codex", "api_key", login("codex"), None, None, 6);
    row("deepseek", "api_key", json!({"source": "login"}), None, None, 7);
    db.execute("INSERT INTO auth_credentials (provider, credential_type, data, created_at, updated_at)
        VALUES ('deepseek', 'api_key', 'not json', 0, 8)", []).unwrap();
    drop(db);

    assert_eq!(omp(dir.path()).unwrap().0, "newer");
    let key = ApiKey("sk-deepseek-secret".into());
    assert!(!format!("{key:?}").contains("secret"), "the key never shows in diagnostics");
    let broken = dir.path().join("broken");
    fs::create_dir(&broken).unwrap();
    assert!(omp(&broken).is_none());
}
