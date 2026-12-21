//! MusicMate server (T2.1): health check, uploads to object storage, and a
//! job queue in PostgreSQL that workers (OMR and others, from T2.3) take jobs from.
#![forbid(unsafe_code)]

pub mod config;
pub mod jobs;
pub mod rate;
pub mod routes;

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
}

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
