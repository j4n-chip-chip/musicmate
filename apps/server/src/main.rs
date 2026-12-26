//! Starts the MusicMate server: reads settings from the environment, opens
//! the database and upload store, starts a worker and serves the API.
#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use musicmate_server::auth::Quotas;
use musicmate_server::config::Config;
use musicmate_server::recognizer::{HttpWorker, Recognizer, run_omr};
use musicmate_server::{AppState, jobs, migrate, open_store, rate::RateLimit, routes};
use object_store::ObjectStore;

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
        client_ip_header: config.client_ip_header.clone(),
        // shortcut: no email service yet, so email login answers "not available"; plug one in here when the host is chosen.
        mailer: None,
        login_url: config.login_url.clone(),
        quotas: Quotas {
            free: config.free_pages,
            plus: config.plus_pages,
        },
    };
    let scanner: Option<Arc<dyn Recognizer>> = match &config.recognizer_url {
        Some(url) => Some(Arc::new(HttpWorker::new(url, JOB_LIMIT)?)),
        None => None,
    };
    tokio::spawn(worker(db, state.store.clone(), scanner));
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

/// Takes jobs one at a time.
async fn worker(
    db: sqlx::PgPool,
    store: Arc<dyn ObjectStore>,
    scanner: Option<Arc<dyn Recognizer>>,
) {
    loop {
        let ran = jobs::run_one(&db, JOB_LIMIT, |j| {
            let (store, scanner) = (store.clone(), scanner.clone());
            async move {
                match (j.kind.as_str(), scanner) {
                    ("omr", Some(scanner)) => {
                        run_omr(store.as_ref(), scanner.as_ref(), &j.input).await
                    }
                    ("omr", None) => {
                        Err("no scanner is set up on this server (RECOGNIZER_URL)".to_string())
                    }
                    (kind, _) => Err(format!("no worker for job kind '{kind}'")),
                }
            }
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
