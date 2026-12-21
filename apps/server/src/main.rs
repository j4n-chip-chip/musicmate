//! Starts the MusicMate server: reads settings from the environment, opens
//! the database and upload store, starts a worker and serves the API.
#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use musicmate_server::auth::Quotas;
use musicmate_server::config::Config;
use musicmate_server::{AppState, jobs, migrate, open_store, rate::RateLimit, routes};

/// Longest one job may run.
const JOB_LIMIT: Duration = Duration::from_secs(300);

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(error = %e, "server stopped");
            eprintln!("musicmate-server: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_vars(|k| std::env::var(k).ok()).map_err(|e| e.to_string())?;
    let db = sqlx::PgPool::connect(&config.database_url)
        .await
        .map_err(|e| format!("database: {e}"))?;
    migrate(&db).await.map_err(|e| format!("migrations: {e}"))?;
    let state = AppState {
        db: db.clone(),
        store: open_store(&config.storage_url)?,
        rate: Arc::new(RateLimit::new(config.rate_per_minute)),
        // shortcut: no email service yet, so email login answers "not available"; plug one in here when the host is chosen.
        mailer: None,
        login_url: config.login_url.clone(),
        quotas: Quotas {
            free: config.free_pages,
            plus: config.plus_pages,
        },
    };
    tokio::spawn(worker(db));
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .map_err(|e| format!("{}: {e}", config.bind))?;
    tracing::info!(addr = %config.bind, "listening");
    axum::serve(
        listener,
        routes::router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .map_err(|e| e.to_string())
}

/// Takes jobs one at a time. No job kinds exist yet: the OMR worker comes in T2.3.
async fn worker(db: sqlx::PgPool) {
    loop {
        let ran = jobs::run_one(&db, JOB_LIMIT, |j| async move {
            Err(format!("no worker for job kind '{}' yet", j.kind))
        })
        .await;
        match ran {
            Ok(true) => {}
            Ok(false) => tokio::time::sleep(Duration::from_secs(1)).await,
            Err(e) => {
                tracing::error!(error = %e, "worker: database problem");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}
