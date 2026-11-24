mod ctx;
mod error;
mod routes;
mod state;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use anyhow::Context;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

use crate::state::{load_weights, AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")))
        .json()
        .init();

    let database_url = std::env::var("DATABASE_URL").context("thiếu DATABASE_URL")?;
    let pool = store::connect(&database_url).await.context("không kết nối được Postgres")?;
    store::migrate(&pool).await.context("chạy migration thất bại")?;

    let guardian_timeout_ms: u64 = std::env::var("GUARDIAN_TIMEOUT_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let state = AppState {
        pool,
        llm: ai::build_client_from_env().await,
        weights: Arc::new(load_weights()),
        guardian_timeout: Duration::from_millis(guardian_timeout_ms),
    };
    tracing::info!(model = state.llm.model(), "LLM client ready");

    // TODO trước khi deploy prod: giới hạn origin về tên miền của web.
    let app = routes::router(state).layer(CorsLayer::permissive()).layer(TraceLayer::new_for_http());

    let port: u16 = std::env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "api listening");
    axum::serve(listener, app).with_graceful_shutdown(shutdown()).await?;
    Ok(())
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
}
