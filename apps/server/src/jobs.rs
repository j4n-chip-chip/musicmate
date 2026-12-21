//! The job queue in PostgreSQL: create, claim (one worker per job), finish,
//! retry on failure or time-out.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// A job's saved state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Job {
    /// Its id.
    pub id: Uuid,
    /// What work it is, e.g. "omr".
    pub kind: String,
    /// Its input.
    pub input: Value,
    /// queued, running, done or failed.
    pub status: String,
    /// Tries so far.
    pub attempts: i32,
    /// The answer, once done.
    pub result: Option<Value>,
    /// Why the last try failed.
    pub error: Option<String>,
    /// Who asked for it.
    #[serde(skip)]
    pub owner: Option<Uuid>,
}

fn job(row: &sqlx::postgres::PgRow) -> Result<Job, sqlx::Error> {
    Ok(Job {
        id: row.try_get("id")?,
        kind: row.try_get("kind")?,
        input: row.try_get("input")?,
        status: row.try_get("status")?,
        attempts: row.try_get("attempts")?,
        result: row.try_get("result")?,
        error: row.try_get("error")?,
        owner: row.try_get("owner")?,
    })
}

/// Columns of a [`Job`] (a macro so the SQL stays a fixed string).
macro_rules! columns {
    () => {
        "id, kind, input, status, attempts, result, error, owner"
    };
}

/// Add a job to the queue for `owner`.
pub async fn create(
    db: &PgPool,
    kind: &str,
    input: &Value,
    owner: Uuid,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO jobs (id, kind, input, owner) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(kind)
        .bind(input)
        .bind(owner)
        .execute(db)
        .await?;
    Ok(id)
}

/// A job by id.
pub async fn get(db: &PgPool, id: Uuid) -> Result<Option<Job>, sqlx::Error> {
    let row = sqlx::query(concat!("SELECT ", columns!(), " FROM jobs WHERE id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await?;
    row.as_ref().map(job).transpose()
}

/// Take the oldest waiting job (or a running one past its deadline, whose
/// worker died) and mark it running until `now + limit`. Two workers never
/// get the same job. A stuck job with no tries left is marked failed instead.
pub async fn claim(db: &PgPool, limit: Duration) -> Result<Option<Job>, sqlx::Error> {
    sqlx::query(
        "UPDATE jobs SET status = 'failed', error = 'timed out', updated_at = now()
         WHERE status = 'running' AND deadline < now() AND attempts >= max_attempts",
    )
    .execute(db)
    .await?;
    let row = sqlx::query(concat!(
        "UPDATE jobs SET status = 'running', attempts = attempts + 1,
                deadline = now() + make_interval(secs => $1), updated_at = now()
         WHERE id = (
             SELECT id FROM jobs
             WHERE status = 'queued' OR (status = 'running' AND deadline < now())
             ORDER BY created_at
             FOR UPDATE SKIP LOCKED
             LIMIT 1)
         RETURNING ",
        columns!()
    ))
    .bind(limit.as_secs_f64())
    .fetch_optional(db)
    .await?;
    row.as_ref().map(job).transpose()
}

/// Save a finished job's result.
pub async fn finish(db: &PgPool, id: Uuid, result: &Value) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE jobs SET status = 'done', result = $2, error = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(result)
    .execute(db)
    .await?;
    Ok(())
}

/// Record a failed try: back to the queue while tries are left, else failed.
pub async fn fail(db: &PgPool, id: Uuid, error: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE jobs SET error = $2, updated_at = now(),
                status = CASE WHEN attempts < max_attempts THEN 'queued' ELSE 'failed' END
         WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .execute(db)
    .await?;
    Ok(())
}

/// Claim and run one job with `work`, within `limit`. Gives whether a job was run.
pub async fn run_one<F, Fut>(db: &PgPool, limit: Duration, work: F) -> Result<bool, sqlx::Error>
where
    F: FnOnce(Job) -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    let Some(j) = claim(db, limit).await? else {
        return Ok(false);
    };
    let id = j.id;
    match tokio::time::timeout(limit, work(j)).await {
        Ok(Ok(result)) => finish(db, id, &result).await?,
        Ok(Err(e)) => fail(db, id, &e).await?,
        Err(_) => fail(db, id, "timed out").await?,
    }
    Ok(true)
}
