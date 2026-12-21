//! The HTTP API.

use std::net::SocketAddr;
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use object_store::{ObjectStoreExt, PutPayload, path::Path as StorePath};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{AppState, jobs};

/// Largest upload: a phone photo of a page.
pub const MAX_UPLOAD: usize = 20 * 1024 * 1024;

/// All routes, with the rate limit in front.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route(
            "/uploads",
            post(upload).layer(DefaultBodyLimit::max(MAX_UPLOAD)),
        )
        .route("/jobs", post(create_job))
        .route("/jobs/{id}", get(get_job))
        .layer(middleware::from_fn_with_state(state.clone(), limit))
        .with_state(state)
}

async fn limit(State(s): State<AppState>, request: Request, next: Next) -> Response {
    let ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    if let Some(ip) = ip
        && !s.rate.allow(ip, Instant::now())
    {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"error": "too many requests, wait a minute"})),
        )
            .into_response();
    }
    next.run(request).await
}

fn server_error(e: impl std::fmt::Display) -> Response {
    tracing::error!(error = %e, "request failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error": "server problem, try again"})),
    )
        .into_response()
}

async fn health(State(s): State<AppState>) -> Response {
    match sqlx::query("SELECT 1").execute(&s.db).await {
        Ok(_) => Json(json!({"status": "ok"})).into_response(),
        Err(e) => {
            tracing::error!(error = %e, "health: database down");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"status": "database down"})),
            )
                .into_response()
        }
    }
}

async fn upload(State(s): State<AppState>, body: Bytes) -> Response {
    if body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "empty upload"})),
        )
            .into_response();
    }
    let key = format!("uploads/{}", Uuid::new_v4());
    match s
        .store
        .put(&StorePath::from(key.as_str()), PutPayload::from(body))
        .await
    {
        Ok(_) => (StatusCode::CREATED, Json(json!({"key": key}))).into_response(),
        Err(e) => server_error(e),
    }
}

#[derive(Deserialize)]
struct NewJob {
    kind: String,
    input: Value,
}

async fn create_job(State(s): State<AppState>, Json(j): Json<NewJob>) -> Response {
    if j.kind.is_empty() || j.kind.len() > 40 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "bad job kind"})),
        )
            .into_response();
    }
    match jobs::create(&s.db, &j.kind, &j.input).await {
        Ok(id) => (StatusCode::CREATED, Json(json!({"id": id}))).into_response(),
        Err(e) => server_error(e),
    }
}

async fn get_job(State(s): State<AppState>, Path(id): Path<Uuid>) -> Response {
    match jobs::get(&s.db, id).await {
        Ok(Some(j)) => Json(j).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, Json(json!({"error": "no such job"}))).into_response(),
        Err(e) => server_error(e),
    }
}
