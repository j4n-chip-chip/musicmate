//! MusicMate server (T2.1): health check, uploads to object storage, and a
//! job queue in PostgreSQL that workers (OMR and others, from T2.3) take jobs from.
#![forbid(unsafe_code)]

pub mod auth;
pub mod config;
pub mod jobs;
pub mod mail;
pub mod rate;
pub mod recognizer;
pub mod routes;
mod share;

use std::pin::Pin;
use std::sync::Arc;

use object_store::ObjectStore;

/// Shared by every request.
#[derive(Clone)]
pub struct AppState {
    /// The database.
    pub db: sqlx::PgPool,
    /// Where uploads are kept.
    pub store: Arc<dyn ObjectStore>,
    /// Requests per minute per address.
    pub rate: Arc<rate::RateLimit>,
    /// The proxy's header with the visitor's address, if there is a proxy.
    pub client_ip_header: Option<String>,
    /// Sends a login code (to, code); `None` without an email service.
    pub mailer: Option<Mailer>,
    /// Scan pages per month.
    pub quotas: auth::Quotas,
}

/// Sends one email with a login code: (address, code).
pub type Mailer = Arc<dyn Fn(String, String) -> Sending + Send + Sync>;

/// An email on its way.
pub type Sending = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

/// Open the upload store named by `STORAGE_URL`.
pub fn open_store(url: &str) -> Result<Arc<dyn ObjectStore>, String> {
    if let Some(path) = url.strip_prefix("file://") {
        std::fs::create_dir_all(path).map_err(|e| format!("{path}: {e}"))?;
        let local = object_store::local::LocalFileSystem::new_with_prefix(path)
            .map_err(|e| e.to_string())?;
        return Ok(Arc::new(local));
    }
    let s3 = object_store::aws::AmazonS3Builder::from_env()
        .with_url(url)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(s3))
}

/// Run the database migrations.
pub async fn migrate(db: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(db).await
}
