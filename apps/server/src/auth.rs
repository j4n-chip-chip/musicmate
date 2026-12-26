//! Accounts (T2.2): email-link login, teacher-made student accounts,
//! session tokens, and monthly scan-page quotas. Only hashes of login codes
//! and tokens are stored, and none of them is ever logged.

use axum::Json;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::json;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::AppState;

/// How long an emailed login code works, in minutes.
pub const EMAIL_CODE_MINUTES: i32 = 15;
/// Most unused codes one address can have at a time, so nobody can flood a mailbox.
pub const MAX_CODES: i64 = 3;
/// How long a teacher-made student code works, in days.
pub const STUDENT_CODE_DAYS: i32 = 7;
/// How long a login lasts, in days.
pub const SESSION_DAYS: i32 = 30;

/// A signed-in user.
#[derive(Debug, Clone, PartialEq)]
pub struct User {
    /// Their id.
    pub id: Uuid,
    /// adult, teacher or student.
    pub role: String,
    /// free or plus.
    pub plan: String,
}

/// A new secret code or token: 244 random bits from two random UUIDs
/// (the operating system's secure random source).
pub fn new_secret() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// A short code to type in from an email, like `k7mx-2pqd`: almost 40 random bits,
/// without letters that look alike. It lives minutes, so guessing is hopeless.
fn short_code() -> String {
    const LETTERS: &[u8; 31] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let id = Uuid::new_v4();
    let mut code: String = id.as_bytes()[8..]
        .iter()
        .map(|b| char::from(LETTERS[usize::from(b % 31)]))
        .collect();
    code.insert(4, '-');
    code
}

async fn save_code(db: &PgPool, user: Uuid, code: &str, minutes: i32) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO login_codes (code_hash, user_id, expires_at)
         VALUES (sha256(convert_to($1, 'UTF8')), $2, now() + make_interval(mins => $3))",
    )
    .bind(code)
    .bind(user)
    .bind(minutes)
    .execute(db)
    .await?;
    Ok(())
}

/// Find or make the account for `email` and give a new login code for it, or
/// `None` when it got [`MAX_CODES`] already. `teacher` only counts when the
/// account is new.
pub async fn email_code(
    db: &PgPool,
    email: &str,
    teacher: bool,
) -> Result<Option<String>, sqlx::Error> {
    let role = if teacher { "teacher" } else { "adult" };
    let row = sqlx::query(
        "INSERT INTO users (id, email, role) VALUES ($1, lower($2), $3)
         ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email
         RETURNING id",
    )
    .bind(Uuid::new_v4())
    .bind(email.trim())
    .bind(role)
    .fetch_one(db)
    .await?;
    let user: Uuid = row.try_get("id")?;
    let sent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM login_codes WHERE user_id = $1 AND expires_at > now()",
    )
    .bind(user)
    .fetch_one(db)
    .await?;
    if sent >= MAX_CODES {
        return Ok(None);
    }
    let code = short_code();
    save_code(db, user, &code, EMAIL_CODE_MINUTES).await?;
    Ok(Some(code))
}

/// A teacher makes a student account (no email) and gets its one-time code.
pub async fn add_student(
    db: &PgPool,
    teacher: &User,
    name: &str,
) -> Result<(Uuid, String), sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, name, role, teacher_id) VALUES ($1, $2, 'student', $3)")
        .bind(id)
        .bind(name.trim())
        .bind(teacher.id)
        .execute(db)
        .await?;
    let code = new_secret();
    save_code(db, id, &code, STUDENT_CODE_DAYS * 24 * 60).await?;
    Ok((id, code))
}

/// Swap a login code (used once) for a session token, or `None` if the code
/// is wrong, used or expired.
pub async fn verify(db: &PgPool, code: &str) -> Result<Option<String>, sqlx::Error> {
    let row = sqlx::query(
        "DELETE FROM login_codes
         WHERE code_hash = sha256(convert_to($1, 'UTF8')) AND expires_at > now()
         RETURNING user_id",
    )
    .bind(code)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let token = new_secret();
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at)
         VALUES (sha256(convert_to($1, 'UTF8')), $2, now() + make_interval(days => $3))",
    )
    .bind(&token)
    .bind(row.try_get::<Uuid, _>("user_id")?)
    .bind(SESSION_DAYS)
    .execute(db)
    .await?;
    Ok(Some(token))
}

/// End the session of `token`.
pub async fn sign_out(db: &PgPool, token: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = sha256(convert_to($1, 'UTF8'))")
        .bind(token)
        .execute(db)
        .await?;
    Ok(())
}

/// The user a session token belongs to, if it is valid.
pub async fn user_for_token(db: &PgPool, token: &str) -> Result<Option<User>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT u.id, u.role, u.plan FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = sha256(convert_to($1, 'UTF8')) AND s.expires_at > now()",
    )
    .bind(token)
    .fetch_optional(db)
    .await?;
    row.map(|r| {
        Ok(User {
            id: r.try_get("id")?,
            role: r.try_get("role")?,
            plan: r.try_get("plan")?,
        })
    })
    .transpose()
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// The session token sent with a request.
pub(crate) fn token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get("authorization")?.to_str().ok()?;
    value.strip_prefix("Bearer ")
}

impl FromRequestParts<AppState> for User {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<User, Response> {
        let token = token(&parts.headers)
            .ok_or_else(|| refuse(StatusCode::UNAUTHORIZED, "please sign in"))?;
        match user_for_token(&s.db, token).await {
            Ok(Some(u)) => Ok(u),
            Ok(None) => Err(refuse(StatusCode::UNAUTHORIZED, "please sign in again")),
            Err(e) => {
                tracing::error!(error = %e, "sign-in check failed");
                Err(refuse(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "server problem, try again",
                ))
            }
        }
    }
}

/// Scan pages allowed each month.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quotas {
    /// Free plan.
    pub free: i32,
    /// Plus plan.
    pub plus: i32,
}

/// Count `pages` scan pages against this month's quota. `Ok(Err((used, limit)))`
/// when they would go over it (nothing is counted then).
pub async fn use_pages(
    db: &PgPool,
    user: &User,
    pages: i32,
    q: Quotas,
) -> Result<Result<(), (i32, i32)>, sqlx::Error> {
    let limit = if user.plan == "plus" { q.plus } else { q.free };
    let row = sqlx::query(
        "INSERT INTO usage (user_id, month, pages)
         SELECT $1, to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM'), $2 WHERE $2 <= $3
         ON CONFLICT (user_id, month) DO UPDATE SET pages = usage.pages + EXCLUDED.pages
         WHERE usage.pages + EXCLUDED.pages <= $3
         RETURNING pages",
    )
    .bind(user.id)
    .bind(pages)
    .bind(limit)
    .fetch_optional(db)
    .await?;
    if row.is_some() {
        return Ok(Ok(()));
    }
    let used = sqlx::query(
        "SELECT pages FROM usage WHERE user_id = $1 AND month = to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM')",
    )
    .bind(user.id)
    .fetch_optional(db)
    .await?
    .map(|r| r.try_get::<i32, _>("pages"))
    .transpose()?
    .unwrap_or(0);
    Ok(Err((used, limit)))
}
