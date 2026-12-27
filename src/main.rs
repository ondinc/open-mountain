use std::net::SocketAddr;
use std::time::Duration;

use open_mountain_hub::store::{SeedConfig, Store};
use open_mountain_hub::{build_router, AppConfig, AppState};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .init();

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);

    let database_url = std::env::var("DATABASE_URL").ok().filter(|s| !s.trim().is_empty());
    let store = match database_url.as_deref() {
        Some(url) if url.starts_with("postgres://") || url.starts_with("postgresql://") => {
            let ca_pem = std::env::var("PANGEA_POSTGRES_CA_PEM").ok();
            tracing::info!("Connecting to PostgreSQL backend");
            Store::connect_postgres(url, ca_pem.as_deref())
                .await
                .expect("failed to connect to PostgreSQL")
        }
        _ => {
            let db_path = std::env::var("OMS_DB_PATH")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "/data/oms.db".to_string());
            tracing::info!(path = %db_path, "Connecting to SQLite backend");
            Store::connect_sqlite(&db_path)
                .await
                .expect("failed to connect to SQLite")
        }
    };

    let seeds = SeedConfig {
        ibuki_api_key_hash: std::env::var("OMS_IBUKI_API_KEY_HASH").ok(),
        ibuki_ltem_api_key_hash: std::env::var("OMS_IBUKI_LTEM_API_KEY_HASH").ok(),
        ibuki_omb_public_key_b64: std::env::var("OMB_IBUKI_PUBLIC_KEY_B64").ok(),
        ibuki_omb_api_key_hash: std::env::var("OMB_IBUKI_API_KEY_HASH").ok(),
        ibuki_omb_key_id: std::env::var("OMB_IBUKI_KEY_ID").ok(),
    };
    store.init(&seeds).await.expect("failed to initialize database schema");

    // Periodic background pruning for expired OMB sightings (72h TTL)
    let prune_store = store.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            if let Err(err) = prune_store.prune_expired_omb_sightings().await {
                tracing::warn!(%err, "OMB expiry prune error");
            }
        }
    });

    let config = AppConfig {
        admin_token: std::env::var("OMS_ADMIN_TOKEN").ok(),
        public_base_url: std::env::var("PUBLIC_BASE_URL").ok(),
        github_repo_url: std::env::var("GITHUB_REPO_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://github.com/ondinc/open-mountain".to_string()),
        ..Default::default()
    };

    let state = AppState::new(store, config);
    let warm_state = state.clone();
    tokio::spawn(async move {
        warm_state.warm_caches().await;
    });
    let app = build_router(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!(%addr, "Open Mountain Network Rust hub listening");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server failed");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutdown signal received, exiting gracefully");
}
