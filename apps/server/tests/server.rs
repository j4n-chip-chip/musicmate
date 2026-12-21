//! T2.1 integration tests against a real PostgreSQL.
//! Set TEST_DATABASE_URL (an account that may create databases). Without it
//! these tests are skipped, unless MM_REQUIRE_DB=1 (CI), where that fails.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use musicmate_server::{AppState, jobs, migrate, open_store, rate::RateLimit, routes};
use object_store::{ObjectStoreExt, path::Path};
use serde_json::{Value, json};
use tower::ServiceExt;

/// A fresh, migrated database just for this test, or `None` to skip.
async fn fresh_db() -> Option<sqlx::PgPool> {
    let Ok(admin_url) = std::env::var("TEST_DATABASE_URL") else {
        assert!(
            std::env::var("MM_REQUIRE_DB").is_err(),
            "MM_REQUIRE_DB is set but TEST_DATABASE_URL is not"
        );
        eprintln!("TEST_DATABASE_URL not set: database test skipped");
        return None;
    };
    let admin = sqlx::PgPool::connect(&admin_url).await.unwrap();
    let name = format!("mm_test_{}", uuid::Uuid::new_v4().simple());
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

fn state(db: sqlx::PgPool, per_minute: u32) -> AppState {
    let dir = std::env::temp_dir().join(format!("mm-uploads-{}", uuid::Uuid::new_v4()));
    AppState {
        db,
        store: open_store(&format!("file://{}", dir.display())).unwrap(),
        rate: Arc::new(RateLimit::new(per_minute)),
    }
}

async fn call(s: &AppState, method: &str, uri: &str, body: Body) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body)
        .unwrap();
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

#[tokio::test]
async fn job_is_created_picked_up_finished_and_stored() {
    let Some(db) = fresh_db().await else { return };
    let s = state(db.clone(), 100);
    let (status, body) = call(
        &s,
        "POST",
        "/jobs",
        Body::from(r#"{"kind":"echo","input":{"page":1}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = body["id"].as_str().unwrap().to_string();

    let ran = jobs::run_one(&db, Duration::from_secs(5), |j| async move {
        assert_eq!(j.status, "running");
        Ok(json!({"notes": j.input["page"]}))
    })
    .await
    .unwrap();
    assert!(ran);

    let (status, job) = call(&s, "GET", &format!("/jobs/{id}"), Body::empty()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(job["status"], "done");
    assert_eq!(job["result"], json!({"notes": 1}));
    assert_eq!(job["attempts"], 1);
    // Nothing left to do.
    assert!(
        !jobs::run_one(&db, Duration::from_secs(5), |_| async { Ok(Value::Null) })
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn failed_job_is_retried_then_marked_failed() {
    let Some(db) = fresh_db().await else { return };
    let id = jobs::create(&db, "omr", &json!({})).await.unwrap();
    for _ in 0..3 {
        assert!(
            jobs::run_one(&db, Duration::from_secs(5), |_| async {
                Err("page too dark".to_string())
            })
            .await
            .unwrap()
        );
    }
    let j = jobs::get(&db, id).await.unwrap().unwrap();
    assert_eq!(
        (j.status.as_str(), j.attempts, j.error.as_deref()),
        ("failed", 3, Some("page too dark"))
    );
    assert!(
        !jobs::run_one(&db, Duration::from_secs(5), |_| async { Ok(Value::Null) })
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn slow_job_times_out_and_goes_back_to_the_queue() {
    let Some(db) = fresh_db().await else { return };
    let id = jobs::create(&db, "omr", &json!({})).await.unwrap();
    jobs::run_one(&db, Duration::from_millis(100), |_| async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        Ok(Value::Null)
    })
    .await
    .unwrap();
    let j = jobs::get(&db, id).await.unwrap().unwrap();
    assert_eq!(
        (j.status.as_str(), j.error.as_deref()),
        ("queued", Some("timed out"))
    );
}

#[tokio::test]
async fn a_dead_workers_job_is_taken_again_after_its_deadline() {
    let Some(db) = fresh_db().await else { return };
    let id = jobs::create(&db, "omr", &json!({})).await.unwrap();
    // A worker claims it and dies without finishing.
    assert_eq!(
        jobs::claim(&db, Duration::from_millis(50))
            .await
            .unwrap()
            .unwrap()
            .id,
        id
    );
    assert!(
        jobs::claim(&db, Duration::from_secs(5))
            .await
            .unwrap()
            .is_none()
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    let again = jobs::claim(&db, Duration::from_secs(5))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((again.id, again.attempts), (id, 2));
}

#[tokio::test]
async fn two_workers_never_get_the_same_job() {
    let Some(db) = fresh_db().await else { return };
    for i in 0..20 {
        jobs::create(&db, "omr", &json!({ "n": i })).await.unwrap();
    }
    let claims = (0..8).map(|_| {
        let db = db.clone();
        tokio::spawn(async move {
            let mut got = Vec::new();
            while let Some(j) = jobs::claim(&db, Duration::from_secs(30)).await.unwrap() {
                got.push(j.id);
            }
            got
        })
    });
    let mut all = Vec::new();
    for c in claims {
        all.extend(c.await.unwrap());
    }
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!((n, all.len()), (20, 20));
}

#[tokio::test]
async fn upload_is_stored_and_health_is_ok() {
    let Some(db) = fresh_db().await else { return };
    let s = state(db, 100);
    let (status, body) = call(&s, "POST", "/uploads", Body::from(vec![1u8, 2, 3])).await;
    assert_eq!(status, StatusCode::CREATED);
    let key = body["key"].as_str().unwrap();
    let saved = s
        .store
        .get(&Path::from(key))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(saved.as_ref(), [1, 2, 3]);
    assert_eq!(
        call(&s, "POST", "/uploads", Body::empty()).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&s, "GET", "/health", Body::empty()).await,
        (StatusCode::OK, json!({"status": "ok"}))
    );
    let missing = format!("/jobs/{}", uuid::Uuid::new_v4());
    assert_eq!(
        call(&s, "GET", &missing, Body::empty()).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn too_many_requests_are_refused() {
    let Some(db) = fresh_db().await else { return };
    let s = state(db, 3);
    for _ in 0..3 {
        assert_eq!(
            call(&s, "GET", "/health", Body::empty()).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        call(&s, "GET", "/health", Body::empty()).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[test]
fn server_refuses_to_start_without_settings() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_musicmate-server"))
        .env_clear()
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("missing setting DATABASE_URL"), "{err}");
}
