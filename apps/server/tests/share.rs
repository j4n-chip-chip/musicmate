//! T2.9: private share links.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::SocketAddr;

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use common::{call, fresh_db, sign_in, state};
use musicmate_server::{AppState, routes};
use serde_json::{Value, json};

const XML: &str = include_str!("../../../fixtures/musicxml/repeats.musicxml");

/// A request with no sign-in, like a friend opening the link.
async fn open(
    s: &AppState,
    method: &str,
    uri: &str,
    form: &str,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form.to_string()))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 2], 5000))));
    let res = tower::ServiceExt::oneshot(routes::router(s.clone()), req)
        .await
        .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, headers, bytes.to_vec())
}

async fn share(s: &AppState, token: &str, xml: &str) -> (String, String) {
    let body = json!({"musicxml": xml, "have_rights": true});
    let (status, made) = call(s, Some(token), "POST", "/shares", body).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let text = |k: &str| made[k].as_str().unwrap().to_string();
    (text("id"), text("path"))
}

#[tokio::test]
async fn a_link_works_without_login_until_it_is_removed() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 1000);
    let ana = sign_in(&s, &outbox, "ana@example.com", false).await;
    let ben = sign_in(&s, &outbox, "ben@example.com", false).await;
    let xml = XML.replace("Repeats and endings", "A &amp; &lt;script&gt;");
    let (id, path) = share(&s, &ana, &xml).await;

    let (status, headers, page) = open(&s, "GET", &path, "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(headers["referrer-policy"], "no-referrer");
    assert!(
        headers["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("default-src 'none'")
    );
    let page = String::from_utf8(page).unwrap();
    assert!(page.contains("Made with MusicMate"));
    assert!(page.contains("A &amp; &lt;script&gt;") && !page.contains("<script>A"));

    let (status, _, file) = open(&s, "GET", &format!("{path}/score.musicxml"), "").await;
    assert_eq!(status, StatusCode::OK);
    let score = mm_score::Score::from_musicxml(&String::from_utf8(file).unwrap()).unwrap();
    assert_eq!(
        score.parts,
        mm_score::Score::from_musicxml(&xml).unwrap().parts
    );

    let (status, _, wav) = open(&s, "GET", &format!("{path}/sound.wav"), "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(wav.starts_with(b"RIFF") && wav.len() > 10 * 22_050 * 2);
    assert!(wav[44..].iter().any(|&b| b != 0), "not silent");

    for file in ["/share/page.js", "/share/verovio.js"] {
        assert_eq!(open(&s, "GET", file, "").await.0, StatusCode::OK);
    }

    // Only the owner sees it in their list and can remove it.
    let (_, mine) = call(&s, Some(&ana), "GET", "/shares", Value::Null).await;
    assert_eq!(mine, json!([{"id": id, "title": "A & <script>"}]));
    let (_, theirs) = call(&s, Some(&ben), "GET", "/shares", Value::Null).await;
    assert_eq!(theirs, json!([]));
    let remove = format!("/shares/{id}");
    let (status, _) = call(&s, Some(&ben), "DELETE", &remove, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(open(&s, "GET", &path, "").await.0, StatusCode::OK);

    let (status, _) = call(&s, Some(&ana), "DELETE", &remove, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for file in ["", "/score.musicxml", "/sound.wav"] {
        let (status, _, _) = open(&s, "GET", &format!("{path}{file}"), "").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{file}");
    }
}

#[tokio::test]
async fn nothing_is_reachable_without_sign_in_or_the_link() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 1000);
    let ana = sign_in(&s, &outbox, "ana@example.com", false).await;
    let (id, _) = share(&s, &ana, XML).await;
    // The id is not the secret, and guesses find nothing.
    for guess in [id.as_str(), "abc", &"0".repeat(64)] {
        for file in ["", "/score.musicxml", "/sound.wav"] {
            let (status, _, _) = open(&s, "GET", &format!("/s/{guess}{file}"), "").await;
            assert_eq!(status, StatusCode::NOT_FOUND);
        }
    }
    for (method, uri) in [("GET", "/shares"), ("DELETE", &format!("/shares/{id}"))] {
        assert_eq!(open(&s, method, uri, "").await.0, StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn sharing_needs_the_rights_answer_and_a_real_score() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db, 1000);
    let ana = sign_in(&s, &outbox, "ana@example.com", false).await;
    for body in [
        json!({"musicxml": XML}),
        json!({"musicxml": XML, "have_rights": false}),
        json!({"musicxml": "not music", "have_rights": true}),
    ] {
        let (status, _) = call(&s, Some(&ana), "POST", "/shares", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (_, mine) = call(&s, Some(&ana), "GET", "/shares", Value::Null).await;
    assert_eq!(mine, json!([]));
}

#[tokio::test]
async fn a_takedown_request_is_kept() {
    let Some(db) = fresh_db().await else { return };
    let (s, outbox) = state(db.clone(), 1000);
    let ana = sign_in(&s, &outbox, "ana@example.com", false).await;
    let (id, path) = share(&s, &ana, XML).await;
    let report = format!("{path}/report");
    let (status, _, _) = open(&s, "POST", &report, "contact=x&reason=mine").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = open(&s, "POST", &report, "contact=me%40x.org&reason=my+song").await;
    assert_eq!(status, StatusCode::OK);
    call(
        &s,
        Some(&ana),
        "DELETE",
        &format!("/shares/{id}"),
        Value::Null,
    )
    .await;
    let kept: Vec<(String, String)> =
        sqlx::query_as("SELECT share_id::text, reason FROM takedown_requests")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(kept, [(id, "my song".to_string())]);
}
