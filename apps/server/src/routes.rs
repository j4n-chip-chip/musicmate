//! The HTTP API. Everything except health, sign-in and share links needs a session token.

use std::net::SocketAddr;
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, HeaderName, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use object_store::{ObjectStoreExt, PutPayload, path::Path as StorePath};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::{self, User};
use crate::{AppState, jobs};

/// Largest upload: a phone photo of a page.
pub const MAX_UPLOAD: usize = 20 * 1024 * 1024;

/// All routes, with the rate limit in front.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/auth/email", post(login_email))
        .route("/auth/verify", post(login_verify))
        .route("/auth/session", delete(sign_out))
        .route("/students", post(new_student))
        .route(
            "/uploads",
            post(upload).layer(DefaultBodyLimit::max(MAX_UPLOAD)),
        )
        .route("/uploads/{id}", get(get_upload))
        .route("/jobs", post(create_job))
        .route("/jobs/{id}", get(get_job))
        .merge(crate::share::routes())
        .layer(middleware::from_fn_with_state(state.clone(), limit))
        .layer(middleware::from_fn(any_origin))
        .with_state(state)
}

/// The app's pages come from the phone itself, so a web view only lets them
/// talk to us if we say so. Safe for any site: we use no cookies, only tokens.
async fn any_origin(request: Request, next: Next) -> Response {
    const ALLOW: [(HeaderName, &str); 3] = [
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (header::ACCESS_CONTROL_ALLOW_METHODS, "GET, POST, DELETE"),
        (
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "authorization, content-type",
        ),
    ];
    if request.method() == Method::OPTIONS {
        return (StatusCode::NO_CONTENT, ALLOW).into_response();
    }
    (ALLOW, next.run(request).await).into_response()
}

async fn limit(State(s): State<AppState>, request: Request, next: Next) -> Response {
    // Behind a proxy every visitor has the proxy's address; its header has the real one.
    let from_proxy = s
        .client_ip_header
        .as_ref()
        .and_then(|h| request.headers().get(h)?.to_str().ok()?.trim().parse().ok());
    let ip = from_proxy.or_else(|| {
        request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip())
    });
    if let Some(ip) = ip
        && !s.rate.allow(ip, Instant::now())
    {
        return refuse(
            StatusCode::TOO_MANY_REQUESTS,
            "too many requests, wait a minute",
        );
    }
    next.run(request).await
}

pub(crate) fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

pub(crate) fn server_error(e: impl std::fmt::Display) -> Response {
    tracing::error!(error = %e, "request failed");
    refuse(
        StatusCode::INTERNAL_SERVER_ERROR,
        "server problem, try again",
    )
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

#[derive(Deserialize)]
struct EmailLogin {
    email: String,
    #[serde(default)]
    teacher: bool,
}

async fn login_email(State(s): State<AppState>, Json(l): Json<EmailLogin>) -> Response {
    let email = l.email.trim();
    if email.len() > 200 || !email.contains('@') || email.contains(char::is_whitespace) {
        return refuse(
            StatusCode::BAD_REQUEST,
            "that does not look like an email address",
        );
    }
    let Some(send) = s.mailer.clone() else {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "email sign-in is not available yet",
        );
    };
    let code = match auth::email_code(&s.db, email, l.teacher).await {
        Ok(Some(c)) => c,
        Ok(None) => {
            return refuse(
                StatusCode::TOO_MANY_REQUESTS,
                "we already sent you codes, look in your email or wait 15 minutes",
            );
        }
        Err(e) => return server_error(e),
    };
    match send(email.to_string(), code).await {
        // Same answer for new and old accounts: nobody can test which emails have one.
        Ok(()) => (
            StatusCode::ACCEPTED,
            Json(json!({"status": "check your email"})),
        )
            .into_response(),
        Err(e) => server_error(e),
    }
}

async fn sign_out(State(s): State<AppState>, headers: HeaderMap) -> Response {
    match auth::sign_out(&s.db, auth::token(&headers).unwrap_or_default()).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => server_error(e),
    }
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

async fn login_verify(State(s): State<AppState>, Json(c): Json<Code>) -> Response {
    // People may type capitals and leave out the dash.
    let typed = c.code.trim().to_lowercase();
    let code = match (typed.len(), typed.split_at_checked(4)) {
        (8, Some((a, b))) => format!("{a}-{b}"),
        _ => typed,
    };
    match auth::verify(&s.db, &code).await {
        Ok(Some(token)) => Json(json!({"token": token})).into_response(),
        Ok(None) => refuse(
            StatusCode::UNAUTHORIZED,
            "this link or code is wrong, used or too old",
        ),
        Err(e) => server_error(e),
    }
}

#[derive(Deserialize)]
struct NewStudent {
    name: String,
}

async fn new_student(State(s): State<AppState>, user: User, Json(n): Json<NewStudent>) -> Response {
    if user.role != "teacher" {
        return refuse(StatusCode::FORBIDDEN, "only teachers can add students");
    }
    if n.name.trim().is_empty() || n.name.len() > 100 {
        return refuse(StatusCode::BAD_REQUEST, "please give the student's name");
    }
    match auth::add_student(&s.db, &user, &n.name).await {
        Ok((id, code)) => {
            (StatusCode::CREATED, Json(json!({"id": id, "code": code}))).into_response()
        }
        Err(e) => server_error(e),
    }
}

async fn upload(State(s): State<AppState>, user: User, body: Bytes) -> Response {
    if body.is_empty() {
        return refuse(StatusCode::BAD_REQUEST, "empty upload");
    }
    let id = Uuid::new_v4();
    let key = format!("uploads/{id}");
    if let Err(e) = s
        .store
        .put(&StorePath::from(key.as_str()), PutPayload::from(body))
        .await
    {
        return server_error(e);
    }
    let saved = sqlx::query("INSERT INTO uploads (key, owner) VALUES ($1, $2)")
        .bind(&key)
        .bind(user.id)
        .execute(&s.db)
        .await;
    match saved {
        Ok(_) => (StatusCode::CREATED, Json(json!({"id": id}))).into_response(),
        Err(e) => server_error(e),
    }
}

async fn get_upload(State(s): State<AppState>, user: User, Path(id): Path<Uuid>) -> Response {
    let key = format!("uploads/{id}");
    let owner = sqlx::query_scalar::<_, Uuid>("SELECT owner FROM uploads WHERE key = $1")
        .bind(&key)
        .fetch_optional(&s.db)
        .await;
    match owner {
        Ok(None) => return refuse(StatusCode::NOT_FOUND, "no such file"),
        Ok(Some(o)) if o != user.id => {
            return refuse(StatusCode::FORBIDDEN, "this file is not yours");
        }
        Ok(Some(_)) => {}
        Err(e) => return server_error(e),
    }
    let bytes = match s.store.get(&StorePath::from(key.as_str())).await {
        Ok(r) => r.bytes().await,
        Err(e) => return server_error(e),
    };
    match bytes {
        Ok(b) => b.into_response(),
        Err(e) => server_error(e),
    }
}

#[derive(Deserialize)]
struct NewJob {
    kind: String,
    input: Value,
}

async fn create_job(State(s): State<AppState>, user: User, Json(j): Json<NewJob>) -> Response {
    if j.kind.is_empty() || j.kind.len() > 40 {
        return refuse(StatusCode::BAD_REQUEST, "bad job kind");
    }
    if j.kind == "omr" {
        let Some(ids) = crate::recognizer::upload_ids(&j.input) else {
            return refuse(StatusCode::BAD_REQUEST, "list the uploaded pages to scan");
        };
        let owned = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM uploads WHERE owner = $1 AND key = ANY($2)",
        )
        .bind(user.id)
        .bind(
            ids.iter()
                .map(|id| format!("uploads/{id}"))
                .collect::<Vec<_>>(),
        )
        .fetch_one(&s.db)
        .await;
        match owned {
            Ok(n) if usize::try_from(n).unwrap_or(0) == ids.len() => {}
            Ok(_) => return refuse(StatusCode::FORBIDDEN, "some of these pages are not yours"),
            Err(e) => return server_error(e),
        }
        let pages = i32::try_from(ids.len()).unwrap_or(i32::MAX);
        match auth::use_pages(&s.db, &user, pages, s.quotas).await {
            Ok(Ok(())) => {}
            Ok(Err((used, limit))) => {
                let msg = format!(
                    "You have used {used} of your {limit} scan pages this month. More pages come next month, or with Plus."
                );
                return refuse(StatusCode::FORBIDDEN, &msg);
            }
            Err(e) => return server_error(e),
        }
    }
    match jobs::create(&s.db, &j.kind, &j.input, user.id).await {
        Ok(id) => (StatusCode::CREATED, Json(json!({"id": id}))).into_response(),
        Err(e) => server_error(e),
    }
}

async fn get_job(State(s): State<AppState>, user: User, Path(id): Path<Uuid>) -> Response {
    match jobs::get(&s.db, id).await {
        Ok(Some(j)) if j.owner != Some(user.id) => {
            refuse(StatusCode::FORBIDDEN, "this job is not yours")
        }
        Ok(Some(j)) => Json(j).into_response(),
        Ok(None) => refuse(StatusCode::NOT_FOUND, "no such job"),
        Err(e) => server_error(e),
    }
}
