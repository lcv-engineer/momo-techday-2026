mod ctx;
mod error;
mod rate_limit;
mod receipts;
mod routes;
mod state;
mod turnstile;

use std::{net::SocketAddr, sync::Arc};

use anyhow::Context;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")))
        .json()
        .init();

    let database_url = std::env::var("DATABASE_URL").context("thiếu DATABASE_URL")?;
    let pool = store::connect(&database_url).await.context("không kết nối được Postgres")?;
    store::migrate(&pool).await.context("chạy migration thất bại")?;

    let state = AppState {
        pool,
        llm: ai::build_client_from_env().await,
        limiter: Arc::new(rate_limit::RateLimiter::from_env().await),
        receipts: Arc::new(receipts::Receipts::from_env().await),
        researcher: ai::research::Researcher::from_env().map(Arc::new),
        turnstile: Arc::new(turnstile::Turnstile::from_env()),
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
