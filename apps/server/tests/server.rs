//! T2.1–T2.3 integration tests against a real PostgreSQL (see `common`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use common::*;
use musicmate_server::recognizer::{HttpWorker, run_omr};
use musicmate_server::{AppState, jobs, mail, routes};
use object_store::{ObjectStoreExt, path::Path};
use serde_json::{Value, json};
use std::net::SocketAddr;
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
        // Long enough that a slow CI machine makes the second claim in time.
        jobs::claim(&db, Duration::from_millis(1000))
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
    tokio::time::sleep(Duration::from_millis(1300)).await;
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

/// The answer to /health for a visitor whose proxy header says `ip`.
async fn health_from(s: &AppState, ip: &str) -> StatusCode {
    let req = Request::builder()
        .uri("/health")
        .header("CF-Connecting-IP", ip)
        .extension(ConnectInfo(SocketAddr::from(([10, 0, 0, 1], 5000))))
        .body(Body::empty())
        .unwrap();
    let res = routes::router(s.clone()).oneshot(req).await.unwrap();
    res.status()
}

#[tokio::test]
async fn behind_a_proxy_each_visitor_has_their_own_limit() {
    let Some(db) = fresh_db().await else { return };
    let (mut s, _) = state(db, 1);
    s.client_ip_header = Some("CF-Connecting-IP".into());
    assert_eq!(health_from(&s, "203.0.113.1").await, StatusCode::OK);
    assert_eq!(health_from(&s, "2001:db8::2").await, StatusCode::OK);
    assert_eq!(
        health_from(&s, "203.0.113.1").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    // Nonsense in the header counts as the proxy's own address.
    assert_eq!(health_from(&s, "nonsense").await, StatusCode::OK);
    assert_eq!(
        health_from(&s, "more nonsense").await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn without_a_proxy_the_header_is_ignored() {
    let Some(db) = fresh_db().await else { return };
    let (s, _) = state(db, 1);
    assert_eq!(health_from(&s, "203.0.113.1").await, StatusCode::OK);
    assert_eq!(
        health_from(&s, "203.0.113.2").await,
        StatusCode::TOO_MANY_REQUESTS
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
    let job = scan(&s, &alice, 1).await;
    // Bob may not scan Alice's page either.
    assert_eq!(
        call(&s, Some(&bob), "POST", "/jobs", job.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let (_, job) = call(&s, Some(&alice), "POST", "/jobs", job).await;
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
    let two = scan(&s, &t, 2).await;
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", two.clone()).await.0,
        StatusCode::CREATED
    );
    let (status, body) = call(&s, Some(&t), "POST", "/jobs", two).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        body["error"],
        "You have used 2 of your 3 scan pages this month. More pages come next month, or with Plus."
    );
    let one = scan(&s, &t, 1).await;
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", one).await.0,
        StatusCode::CREATED
    );
    // Plus has more.
    sqlx::query("UPDATE users SET plan = 'plus' WHERE email = 'kim@example.com'")
        .execute(&db)
        .await
        .unwrap();
    let many = scan(&s, &t, 20).await;
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", many).await.0,
        StatusCode::CREATED
    );
    let none = json!({"kind": "omr", "input": {}});
    assert_eq!(
        call(&s, Some(&t), "POST", "/jobs", none).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn login_codes_work_once_and_teachers_make_student_accounts() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 100);
    let adult = sign_in(&s, &outbox, "Lee@Example.com", false).await;
    // The emailed code was used up.
    let code = outbox.lock().unwrap().last().unwrap().1.clone();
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
    let job = scan(&s, student, 1).await;
    assert_eq!(
        call(&s, Some(student), "POST", "/jobs", job).await.0,
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn a_code_can_be_typed_carelessly_and_signing_out_ends_the_session() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 100);
    let email = json!({"email": "ivy@example.com"});
    call(&s, None, "POST", "/auth/email", email).await;
    let code = outbox.lock().unwrap()[0].1.clone();
    assert_eq!((code.len(), code.find('-')), (9, Some(4)));
    let typed = format!(" {} ", code.replace('-', "").to_uppercase());
    let (status, body) = call(&s, None, "POST", "/auth/verify", json!({ "code": typed })).await;
    assert_eq!(status, StatusCode::OK);
    let token = body["token"].as_str();
    assert_eq!(
        call(&s, token, "GET", "/shares", Value::Null).await.0,
        StatusCode::OK
    );
    let (status, _) = call(&s, token, "DELETE", "/auth/session", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        call(&s, token, "GET", "/shares", Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn one_mailbox_gets_only_a_few_codes() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 100);
    let ask = |email: &'static str| {
        let s = s.clone();
        async move { call(&s, None, "POST", "/auth/email", json!({ "email": email })).await }
    };
    for _ in 0..3 {
        assert_eq!(ask("max@example.com").await.0, StatusCode::ACCEPTED);
    }
    assert_eq!(
        ask("MAX@example.com").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(ask("other@example.com").await.0, StatusCode::ACCEPTED);
    assert_eq!(outbox.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn codes_go_out_through_the_email_script() {
    use axum::{Json, Router, response::Redirect, routing::get, routing::post};
    let (seen, mut mail) = tokio::sync::mpsc::unbounded_channel();
    // Like Google: the script runs, then its answer waits at another address.
    let run = move |Json(body): Json<Value>| async move {
        let ok = body["to"] == "zoe@example.com";
        seen.send(body).unwrap();
        Redirect::to(if ok { "/sent" } else { "/failed" })
    };
    let app = Router::new()
        .route("/exec", post(run))
        .route("/sent", get(|| async { "sent" }))
        .route("/failed", get(|| async { "<html>Error</html>" }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/exec", listener.local_addr().unwrap());
    tokio::spawn(async { axum::serve(listener, app).await });

    let send = mail::script(&url).unwrap();
    send("zoe@example.com".into(), "abcd-2345".into())
        .await
        .unwrap();
    let body = mail.recv().await.unwrap();
    assert_eq!(body, json!({"to": "zoe@example.com", "code": "abcd-2345"}));
    let e = send("bad@example.com".into(), "abcd-2345".into()).await;
    assert!(e.is_err());

    // The script's address is a secret.
    let gone = mail::script("http://127.0.0.1:1/secret").unwrap();
    let e = gone("zoe@example.com".into(), "abcd-2345".into()).await;
    assert!(!e.unwrap_err().contains("secret"));
}

#[tokio::test]
async fn the_app_may_call_from_its_own_page() {
    let Some(db) = fresh_db().await else { return };
    let (s, _) = state(db, 1);
    for (method, status) in [("OPTIONS", 204), ("OPTIONS", 204), ("GET", 200)] {
        let req = Request::builder()
            .method(method)
            .uri("/health")
            .extension(ConnectInfo(SocketAddr::from(([10, 0, 0, 1], 5000))))
            .body(Body::empty())
            .unwrap();
        let res = routes::router(s.clone()).oneshot(req).await.unwrap();
        assert_eq!(res.status(), status);
        assert_eq!(res.headers()["access-control-allow-origin"], "*");
    }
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

/// One page of 2/4 whose second bar is a beat short.
const SCANNED: &str = r#"<score-partwise><part-list><score-part id="P1"/></part-list>
  <part id="P1"><measure number="1"><attributes><divisions>1</divisions>
  <time><beats>2</beats><beat-type>4</beat-type></time></attributes>
  <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note></measure>
  <measure number="2"><note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>
  </part></score-partwise>"#;

/// A stand-in scanner worker speaking the worker protocol: `POST /recognize`.
async fn fake_worker() -> String {
    let app = axum::Router::new().route(
        "/recognize",
        axum::routing::post(|body: axum::body::Bytes| async move {
            if body.as_ref() == b"blank" {
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "no music found".to_string(),
                )
            } else {
                (StatusCode::OK, SCANNED.to_string())
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

#[tokio::test]
async fn scan_job_reads_pages_through_the_worker_and_flags_short_bars() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db.clone(), 100);
    let t = sign_in(&s, &outbox, "scan@example.com", false).await;
    let (status, job) = call(&s, Some(&t), "POST", "/jobs", scan(&s, &t, 2).await).await;
    assert_eq!(status, StatusCode::CREATED);
    // Which scanner is used is only a URL: the same adapter for any worker.
    let scanner = HttpWorker::new(&fake_worker().await, Duration::from_secs(10)).unwrap();
    let store = s.store.clone();
    let ran = jobs::run_one(&db, Duration::from_secs(10), |j| async move {
        run_omr(store.as_ref(), &scanner, &j.input).await
    })
    .await
    .unwrap();
    assert!(ran);
    let (_, done) = call(
        &s,
        Some(&t),
        "GET",
        &format!("/jobs/{}", job["id"].as_str().unwrap()),
        Value::Null,
    )
    .await;
    assert_eq!(done["status"], "done");
    let pages = done["result"]["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 2);
    assert!(
        pages[0]["musicxml"]
            .as_str()
            .unwrap()
            .contains("score-partwise")
    );
    assert_eq!(
        pages[0]["flagged_bars"],
        json!([{"part": 0, "measure": 1, "voice": "1", "found": "1/4", "expected": "1/2"}])
    );
}

#[tokio::test]
async fn a_page_the_worker_cannot_read_fails_the_job_with_its_reason() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db.clone(), 100);
    let t = sign_in(&s, &outbox, "blank@example.com", false).await;
    let id = upload(&s, &t, b"blank").await;
    let input = json!({ "uploads": [id] });
    let scanner = HttpWorker::new(&fake_worker().await, Duration::from_secs(10)).unwrap();
    let err = run_omr(s.store.as_ref(), &scanner, &input)
        .await
        .unwrap_err();
    assert!(err.contains("no music found"), "{err}");
    let nobody = HttpWorker::new("http://127.0.0.1:9", Duration::from_secs(2)).unwrap();
    assert!(
        run_omr(s.store.as_ref(), &nobody, &input)
            .await
            .unwrap_err()
            .contains("not reachable")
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
