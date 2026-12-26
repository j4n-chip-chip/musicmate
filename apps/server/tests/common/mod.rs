//! Helpers shared by the server's integration tests.
//! Set TEST_DATABASE_URL (an account that may create databases). Without it
//! the database tests are skipped, unless MM_REQUIRE_DB=1 (CI), where that fails.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use musicmate_server::auth::{self, Quotas};

use musicmate_server::{AppState, Mailer, migrate, open_store, rate::RateLimit, routes};

use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

/// A fresh, migrated database just for this test, or `None` to skip.
pub async fn fresh_db() -> Option<sqlx::PgPool> {
    let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") else {
        assert!(
            std::env::var("MM_REQUIRE_DB").is_err(),
            "MM_REQUIRE_DB is set but TEST_DATABASE_URL is not"
        );
        eprintln!("TEST_DATABASE_URL not set: database test skipped");
        return None;
    };
    let admin = sqlx::PgPool::connect(&admin_url).await.unwrap();
    let name = format!("mm_test_{}", Uuid::new_v4().simple());
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let (base, _) = admin_url.rsplit_once('/').unwrap();
    let db = sqlx::PgPool::connect(&format!("{base}/{name}"))
        .await
        .unwrap();
    migrate(&db).await.unwrap();
    Some(db)
}

/// Emails "sent" by the server: (to, link).
pub type Outbox = Arc<Mutex<Vec<(String, String)>>>;

pub fn state(db: sqlx::PgPool, per_minute: u32) -> (AppState, Outbox) {
    let dir = std::env::temp_dir().join(format!("mm-uploads-{}", Uuid::new_v4()));
    let outbox: Outbox = Arc::default();
    let sent = outbox.clone();
    let mailer: Mailer = Arc::new(move |to: &str, link: &str| {
        sent.lock()
            .unwrap()
            .push((to.to_string(), link.to_string()));
        Ok(())
    });
    let s = AppState {
        db,
        store: open_store(&format!("file://{}", dir.display())).unwrap(),
        rate: Arc::new(RateLimit::new(per_minute)),
        client_ip_header: None,
        mailer: Some(mailer),
        login_url: "musicmate://login?code=".into(),
        quotas: Quotas { free: 3, plus: 100 },
    };
    (s, outbox)
}

pub async fn call(
    s: &AppState,
    token: Option<&str>,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let mut req = req.body(body).unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 1], 5000))));
    let res = routes::router(s.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Sign in through the API with an emailed link. Gives the session token.
pub async fn sign_in(s: &AppState, outbox: &Outbox, email: &str, teacher: bool) -> String {
    let (status, _) = call(
        s,
        None,
        "POST",
        "/auth/email",
        json!({"email": email, "teacher": teacher}),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let link = outbox.lock().unwrap().last().unwrap().1.clone();
    let code = link.strip_prefix("musicmate://login?code=").unwrap();
    let (status, body) = call(s, None, "POST", "/auth/verify", json!({ "code": code })).await;
    assert_eq!(status, StatusCode::OK);
    body["token"].as_str().unwrap().to_string()
}

/// Upload one page through the API: its id.
pub async fn upload(s: &AppState, token: &str, bytes: &'static [u8]) -> String {
    let mut req = Request::builder()
        .method("POST")
        .uri("/uploads")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(bytes))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 9], 5000))));
    let res = routes::router(s.clone()).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    body["id"].as_str().unwrap().to_string()
}

/// An `omr` job input with `n` freshly uploaded pages.
pub async fn scan(s: &AppState, token: &str, n: usize) -> Value {
    let mut ids = Vec::new();
    for _ in 0..n {
        ids.push(upload(s, token, b"page").await);
    }
    json!({"kind": "omr", "input": {"uploads": ids}})
}

/// A user made straight in the database: their id.
pub async fn owner(db: &sqlx::PgPool) -> Uuid {
    let code = auth::email_code(
        db,
        &format!("{}@example.com", Uuid::new_v4().simple()),
        false,
    )
    .await
    .unwrap();
    let token = auth::verify(db, &code).await.unwrap().unwrap();
    auth::user_for_token(db, &token).await.unwrap().unwrap().id
}
