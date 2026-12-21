//! T2.2: no login code or token is ever written to the logs. In its own test
//! program so the log collector sees every line.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use serde_json::{Value, json};

/// Collects everything logged, at every level.
#[derive(Clone, Default)]
struct LogBuffer(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for LogBuffer {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn codes_and_tokens_are_never_logged() {
    let Some(db) = fresh_db().await else { return };
    let logs = LogBuffer::default();
    let writer = logs.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::set_global_default(subscriber).unwrap();
    let (s, outbox) = state(db, 100);
    let token = sign_in(&s, &outbox, "quiet@example.com", true).await;
    let (_, student) = call(
        &s,
        Some(&token),
        "POST",
        "/students",
        json!({"name": "Ann"}),
    )
    .await;
    call(
        &s,
        Some(&token),
        "GET",
        "/jobs/00000000-0000-0000-0000-000000000000",
        Value::Null,
    )
    .await;
    call(&s, Some("wrong-token"), "GET", "/health", Value::Null).await;
    let text = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
    assert!(!text.is_empty(), "the test should see some logs");
    let link = outbox.lock().unwrap()[0].1.clone();
    for secret in [
        token.as_str(),
        link.rsplit('=').next().unwrap(),
        student["code"].as_str().unwrap(),
    ] {
        assert!(!text.contains(secret), "a secret was logged");
    }
}
