//! T2.1 and T2.2 integration tests against a real PostgreSQL (see `common`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::SocketAddr;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use common::*;
use musicmate_server::{jobs, routes};
use object_store::{ObjectStoreExt, path::Path};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

#[tokio::test]
async fn job_is_created_picked_up_finished_and_stored() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db.clone(), 100);
    let token = sign_in(&s, &outbox, "pat@example.com", false).await;
    let (status, body) = call(
        &s,
        Some(&token),
        "POST",
        "/jobs",
        json!({"kind": "echo", "input": {"page": 1}}),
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

    let (status, job) = call(&s, Some(&token), "GET", &format!("/jobs/{id}"), Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (
            job["status"].clone(),
            job["result"].clone(),
            job["attempts"].clone()
        ),
        (json!("done"), json!({"notes": 1}), json!(1))
    );
    assert!(
        !jobs::run_one(&db, Duration::from_secs(5), |_| async { Ok(Value::Null) })
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn failed_job_is_retried_then_marked_failed() {
    let Some(db) = fresh_db().await else { return };
    let id = jobs::create(&db, "omr", &json!({}), owner(&db).await)
        .await
        .unwrap();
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
    let id = jobs::create(&db, "omr", &json!({}), owner(&db).await)
        .await
        .unwrap();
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
    let id = jobs::create(&db, "omr", &json!({}), owner(&db).await)
        .await
        .unwrap();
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
    let who = owner(&db).await;
    for i in 0..20 {
        jobs::create(&db, "omr", &json!({ "n": i }), who)
            .await
            .unwrap();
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
    let (s, outbox) = state(db, 100);
    let token = sign_in(&s, &outbox, "sam@example.com", false).await;
    let t = Some(token.as_str());
    let mut req = Request::builder()
        .method("POST")
        .uri("/uploads")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(vec![1u8, 2, 3]))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 2], 5000))));
    let res = routes::router(s.clone()).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    let id = body["id"].as_str().unwrap();
    let saved = s
        .store
        .get(&Path::from(format!("uploads/{id}")))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(saved.as_ref(), [1, 2, 3]);
    assert_eq!(
        call(&s, t, "POST", "/uploads", Value::Null).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&s, None, "GET", "/health", Value::Null).await,
        (StatusCode::OK, json!({"status": "ok"}))
    );
    let missing = format!("/jobs/{}", Uuid::new_v4());
    assert_eq!(
        call(&s, t, "GET", &missing, Value::Null).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn too_many_requests_are_refused() {
    let Some(db) = fresh_db().await else { return };
    let (s, _) = state(db, 3);
    for _ in 0..3 {
        assert_eq!(
            call(&s, None, "GET", "/health", Value::Null).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        call(&s, None, "GET", "/health", Value::Null).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn no_token_or_a_bad_one_is_401() {
    let Some(db) = fresh_db().await else { return };
    let (s, _) = state(db, 100);
    for (token, path) in [
        (None, "/jobs/00000000-0000-0000-0000-000000000000"),
        (
            Some("made-up"),
            "/uploads/00000000-0000-0000-0000-000000000000",
        ),
    ] {
        assert_eq!(
            call(&s, token, "GET", path, Value::Null).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        call(
            &s,
            None,
            "POST",
            "/jobs",
            json!({"kind": "omr", "input": {}})
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&s, None, "POST", "/auth/verify", json!({"code": "made-up"}))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn another_users_file_and_job_are_403() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 100);
    let alice = sign_in(&s, &outbox, "alice@example.com", false).await;
    let bob = sign_in(&s, &outbox, "bob@example.com", false).await;
    let mut req = Request::builder()
        .method("POST")
        .uri("/uploads")
        .header("authorization", format!("Bearer {alice}"))
        .body(Body::from("page"))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 3], 5000))));
    let res = routes::router(s.clone()).oneshot(req).await.unwrap();
    let body: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    let file = format!("/uploads/{}", body["id"].as_str().unwrap());
    assert_eq!(
        call(&s, Some(&alice), "GET", &file, Value::Null).await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&s, Some(&bob), "GET", &file, Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    let (_, job) = call(
        &s,
        Some(&alice),
        "POST",
        "/jobs",
        json!({"kind": "omr", "input": {}}),
    )
    .await;
    let job = format!("/jobs/{}", job["id"].as_str().unwrap());
    assert_eq!(
        call(&s, Some(&bob), "GET", &job, Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn going_over_the_quota_says_so_clearly() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db.clone(), 100);
    let t = sign_in(&s, &outbox, "kim@example.com", false).await;
    let scan = |pages: i64| json!({"kind": "omr", "input": {"pages": pages}});
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", scan(2)).await.0,
        StatusCode::CREATED
    );
    let (status, body) = call(&s, Some(&t), "POST", "/jobs", scan(2)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        body["error"],
        "You have used 2 of your 3 scan pages this month. More pages come next month, or with Plus."
    );
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", scan(1)).await.0,
        StatusCode::CREATED
    );
    // Plus has more.
    sqlx::query("UPDATE users SET plan = 'plus' WHERE email = 'kim@example.com'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", scan(50)).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn login_codes_work_once_and_teachers_make_student_accounts() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 100);
    let adult = sign_in(&s, &outbox, "Lee@Example.com", false).await;
    // The emailed code was used up.
    let link = outbox.lock().unwrap().last().unwrap().1.clone();
    let code = link.rsplit('=').next().unwrap();
    assert_eq!(
        call(&s, None, "POST", "/auth/verify", json!({ "code": code }))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    // Same email, any capitals: same account, still not a teacher.
    sign_in(&s, &outbox, "lee@example.com", true).await;
    assert_eq!(
        call(
            &s,
            Some(&adult),
            "POST",
            "/students",
            json!({"name": "Mia"})
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    let teacher = sign_in(&s, &outbox, "teacher@example.com", true).await;
    let (status, body) = call(
        &s,
        Some(&teacher),
        "POST",
        "/students",
        json!({"name": "Mia"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, student) = call(
        &s,
        None,
        "POST",
        "/auth/verify",
        json!({"code": body["code"]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let student = student["token"].as_str().unwrap();
    assert_eq!(
        call(&s, Some(student), "POST", "/students", json!({"name": "X"}))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            &s,
            Some(student),
            "POST",
            "/jobs",
            json!({"kind": "omr", "input": {}})
        )
        .await
        .0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn email_login_without_an_email_service_is_unavailable() {
    let Some(db) = fresh_db().await else { return };
    let (mut s, _) = state(db, 100);
    s.mailer = None;
    let (status, _) = call(
        &s,
        None,
        "POST",
        "/auth/email",
        json!({"email": "a@example.com"}),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        call(&s, None, "POST", "/auth/email", json!({"email": "nope"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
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
