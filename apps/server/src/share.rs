//! Private share links (T2.9). A score is private until its owner makes a
//! link; whoever has the link can view and play it without signing in, until
//! the owner removes it. The link's secret is stored only as a hash and is
//! never logged.

use axum::extract::{Form, Path, State};
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use mm_score::Score;
use mm_synth::{Event, Player, Timbre};
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{User, new_secret};
use crate::routes::{refuse, server_error};

/// Verovio (LGPL-3.0) is sent to the browser unchanged, as its own file.
const VEROVIO: &str = include_str!("../../app/assets/verovio/verovio-toolkit-wasm.js");
const PAGE_JS: &str = include_str!("../assets/share.js");
const RATE: u32 = 22_050;
/// Longest piece the link page plays, so one request can't use up the server.
const MAX_SECONDS: f64 = 600.0;

/// Only our own files may run or load on the link pages.
const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
style-src 'unsafe-inline'; img-src data:; font-src data:; media-src 'self'; \
connect-src 'self' data:; form-action 'self'; frame-ancestors 'none'; base-uri 'none'";

/// Headers for everything behind a link: not cached (removing a link works at
/// once), not indexed, and the secret address is never sent to other sites.
const HEADERS: [(HeaderName, &str); 5] = [
    (header::CACHE_CONTROL, "no-store"),
    (header::REFERRER_POLICY, "no-referrer"),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::CONTENT_SECURITY_POLICY, CSP),
    (HeaderName::from_static("x-robots-tag"), "noindex"),
];

/// The share routes.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/shares", post(create).get(list))
        .route("/shares/{id}", delete(remove))
        .route("/s/{token}", get(page))
        .route("/s/{token}/score.musicxml", get(score))
        .route("/s/{token}/sound.wav", get(sound))
        .route("/s/{token}/report", post(report))
        .route("/share/verovio.js", get(|| async { script(VEROVIO) }))
        .route("/share/page.js", get(|| async { script(PAGE_JS) }))
}

fn script(text: &'static str) -> Response {
    ([(header::CONTENT_TYPE, "text/javascript")], text).into_response()
}

#[derive(Deserialize)]
struct NewShare {
    musicxml: String,
    /// The owner's "yes" to "Do you have the right to share this?".
    #[serde(default)]
    have_rights: bool,
}

async fn create(State(s): State<AppState>, user: User, Json(n): Json<NewShare>) -> Response {
    if !n.have_rights {
        return refuse(
            StatusCode::BAD_REQUEST,
            "Do you have the right to share this? Only share music you may share.",
        );
    }
    let Ok(parsed) = Score::from_musicxml(&n.musicxml) else {
        return refuse(StatusCode::BAD_REQUEST, "this is not a MusicXML score");
    };
    let (id, token) = (Uuid::new_v4(), new_secret());
    // shortcut: no limit on links per account beyond the request rate; add one if storage is abused.
    let saved = sqlx::query(
        "INSERT INTO shares (id, token_hash, owner, title, musicxml)
         VALUES ($1, sha256(convert_to($2, 'UTF8')), $3, $4, $5)",
    )
    .bind(id)
    .bind(&token)
    .bind(user.id)
    .bind(&parsed.title)
    .bind(parsed.to_musicxml())
    .execute(&s.db)
    .await;
    match saved {
        Ok(_) => (
            StatusCode::CREATED,
            Json(json!({"id": id, "path": format!("/s/{token}")})),
        )
            .into_response(),
        Err(e) => server_error(e),
    }
}

async fn list(State(s): State<AppState>, user: User) -> Response {
    let rows = sqlx::query("SELECT id, title FROM shares WHERE owner = $1 ORDER BY created_at, id")
        .bind(user.id)
        .fetch_all(&s.db)
        .await;
    let list = rows.and_then(|rows| {
        rows.iter()
            .map(|r| {
                Ok(json!({"id": r.try_get::<Uuid, _>("id")?, "title": r.try_get::<String, _>("title")?}))
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()
    });
    match list {
        Ok(l) => Json(l).into_response(),
        Err(e) => server_error(e),
    }
}

async fn remove(State(s): State<AppState>, user: User, Path(id): Path<Uuid>) -> Response {
    let gone = sqlx::query("DELETE FROM shares WHERE id = $1 AND owner = $2")
        .bind(id)
        .bind(user.id)
        .execute(&s.db)
        .await;
    match gone {
        Ok(r) if r.rows_affected() == 1 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => not_found(),
        Err(e) => server_error(e),
    }
}

fn not_found() -> Response {
    refuse(
        StatusCode::NOT_FOUND,
        "this link does not exist or was removed",
    )
}

/// The (id, title, MusicXML) behind a link, or the answer to give instead.
async fn find(s: &AppState, token: &str) -> Result<(Uuid, String, String), Response> {
    let row = sqlx::query(
        "SELECT id, title, musicxml FROM shares WHERE token_hash = sha256(convert_to($1, 'UTF8'))",
    )
    .bind(token)
    .fetch_optional(&s.db)
    .await
    .map_err(server_error)?
    .ok_or_else(not_found)?;
    let get = || -> Result<_, sqlx::Error> {
        Ok((
            row.try_get("id")?,
            row.try_get("title")?,
            row.try_get("musicxml")?,
        ))
    };
    get().map_err(server_error)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn html(body: &str) -> Response {
    let page = format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>MusicMate</title></head>
<body style="font-family: sans-serif; max-width: 900px; margin: auto; padding: 12px; background: white; color: black">
{body}
<footer><p>Made with MusicMate. Sheet music drawing: Verovio (LGPL-3.0).</p></footer>
</body></html>"#
    );
    (HEADERS, Html(page)).into_response()
}

async fn page(State(s): State<AppState>, Path(token): Path<String>) -> Response {
    let title = match find(&s, &token).await {
        Ok((_, title, _)) => escape(&title),
        Err(r) => return r,
    };
    // The token was found, so it is our own letters and digits: safe in the page.
    html(&format!(
        r#"<h1>{title}</h1>
<p><audio controls preload="none" src="/s/{token}/sound.wav" aria-label="Play this score"></audio></p>
<div id="score" data-src="/s/{token}/score.musicxml" role="img" aria-label="Sheet music: {title}">Loading...</div>
<details><summary>Report a copyright problem</summary>
<form method="post" action="/s/{token}/report">
<p><label>Your email<br><input type="email" name="contact" required maxlength="200"></label></p>
<p><label>What is yours, and why should it be removed?<br><textarea name="reason" required maxlength="2000" rows="5" cols="40"></textarea></label></p>
<p><button>Send</button></p>
</form></details>
<script src="/share/verovio.js"></script>
<script src="/share/page.js"></script>"#
    ))
}

async fn score(State(s): State<AppState>, Path(token): Path<String>) -> Response {
    match find(&s, &token).await {
        Ok((_, _, xml)) => (
            HEADERS,
            [(
                header::CONTENT_TYPE,
                "application/vnd.recordare.musicxml+xml",
            )],
            xml,
        )
            .into_response(),
        Err(r) => r,
    }
}

/// The score played with the built-in organ sound, as a mono WAV file.
fn wav(xml: &str) -> Option<Vec<u8>> {
    let score = Score::from_musicxml(xml).ok()?;
    let playback = mm_score::playback(&score, 1.0);
    if playback.length > MAX_SECONDS {
        return None;
    }
    let sample = |secs: f64| (secs * f64::from(RATE)).round() as u64;
    let events = playback
        .notes
        .iter()
        .map(|n| Event {
            key: n.key,
            start: sample(n.start),
            end: sample(n.start + n.length),
        })
        .collect();
    let mut player = Player::new(f64::from(RATE), events, Timbre::Organ, 32);
    let end = sample(playback.length);
    let mut sound = Vec::new();
    // Up to 3 more seconds for the last notes to fade.
    while player.position() < end
        || (!player.is_done() && player.position() < end + 3 * u64::from(RATE))
    {
        sound.push(player.next_sample());
    }
    let peak = sound.iter().fold(1.0_f32, |m, s| m.max(s.abs()));
    let data = u32::try_from(sound.len() * 2).ok()?;
    let mut out = Vec::with_capacity(sound.len() * 2 + 44);
    out.extend(b"RIFF");
    out.extend((data + 36).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend([1, 0, 1, 0]); // PCM, one channel
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]); // bytes per sample, bits
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for s in sound {
        out.extend(((s / peak * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    Some(out)
}

async fn sound(State(s): State<AppState>, Path(token): Path<String>) -> Response {
    let xml = match find(&s, &token).await {
        Ok((_, _, xml)) => xml,
        Err(r) => return r,
    };
    match tokio::task::spawn_blocking(move || wav(&xml)).await {
        Ok(Some(bytes)) => (HEADERS, [(header::CONTENT_TYPE, "audio/wav")], bytes).into_response(),
        Ok(None) => refuse(
            StatusCode::PAYLOAD_TOO_LARGE,
            "this piece is too long to play",
        ),
        Err(e) => server_error(e),
    }
}

#[derive(Deserialize)]
struct Report {
    contact: String,
    reason: String,
}

/// Keep a takedown request for a person to read (docs/takedown.md).
async fn report(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Form(r): Form<Report>,
) -> Response {
    let share = match find(&s, &token).await {
        Ok((id, _, _)) => id,
        Err(r) => return r,
    };
    let (contact, reason) = (r.contact.trim(), r.reason.trim());
    if !contact.contains('@') || contact.len() > 200 || reason.is_empty() || reason.len() > 2000 {
        return refuse(
            StatusCode::BAD_REQUEST,
            "please give your email and the reason",
        );
    }
    let saved = sqlx::query(
        "INSERT INTO takedown_requests (id, share_id, contact, reason) VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(share)
    .bind(contact)
    .bind(reason)
    .execute(&s.db)
    .await;
    match saved {
        Ok(_) => {
            tracing::warn!(%share, "takedown request");
            html("<h1>Thank you</h1><p>We got your request and will look at it.</p>")
        }
        Err(e) => server_error(e),
    }
}
