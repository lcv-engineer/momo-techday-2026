//! Worker: mỗi 5 giây chạy các việc đến hạn theo đồng hồ của từng sandbox.

use std::time::Duration;

use anyhow::Context;
use tracing_subscriber::EnvFilter;

const TICK: Duration = Duration::from_secs(5);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .json()
        .init();
    let database_url = std::env::var("DATABASE_URL").context("thiếu DATABASE_URL")?;
    let pool = store::connect(&database_url).await?;
    store::migrate(&pool).await?;
    tracing::info!("worker started");

    let mut interval = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            _ = interval.tick() => {
                match tick(&pool).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(processed = n, "tick"),
                    Err(e) => tracing::error!(error = %e, "tick failed"),
                }
            }
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    Ok(())
}

/// Chưa có việc theo lịch nào. Các việc sẽ thêm: nhắc góp, kỳ góp hằng tháng, đóng biểu quyết
/// (xem tech-spec-thu-quy-ai.md). Mỗi việc lấy dòng đến hạn bằng `FOR UPDATE SKIP LOCKED`.
async fn tick(_pool: &store::sqlx::PgPool) -> anyhow::Result<usize> {
    Ok(0)
}
