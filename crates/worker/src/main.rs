//! Worker: mỗi 5 giây chạy các việc đến hạn theo đồng hồ của từng sandbox (TS §7).
//!
//! Mỗi việc là một dòng `jobs`, lấy bằng `FOR UPDATE SKIP LOCKED` nên chạy nhiều worker không xử lý trùng.
//! Mỗi việc chạy trong transaction riêng: lỗi một việc không chặn việc khác.

use std::time::Duration;

mod jobs;

use anyhow::Context;
use chrono::{DateTime, Utc};
use serde_json::Value;
use store::sqlx::PgPool;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

use crate::jobs::{Deps, Job, Next};

const TICK: Duration = Duration::from_secs(5);
/// Tối đa số việc mỗi nhịp, để một sandbox vừa tua 3 tháng không chiếm cả nhịp.
const MAX_PER_TICK: usize = 200;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .json()
        .init();
    let database_url = std::env::var("DATABASE_URL").context("thiếu DATABASE_URL")?;
    let pool = store::connect(&database_url).await?;
    store::migrate(&pool).await?;
    let results = match std::env::var("RATE_LIMIT_TABLE").ok().filter(|t| !t.trim().is_empty()) {
        Some(table) => {
            let cfg = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
            Some((aws_sdk_dynamodb::Client::new(&cfg), table))
        }
        None => None,
    };
    let deps = Deps { pool: pool.clone(), results };
    tracing::info!("worker started");

    let mut interval = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            _ = interval.tick() => {
                match tick(&pool, &deps).await {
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

async fn tick(pool: &PgPool, deps: &Deps) -> anyhow::Result<usize> {
    let mut processed = 0;
    while processed < MAX_PER_TICK {
        let mut tx = pool.begin().await?;
        let row: Option<(Uuid, Uuid, String, DateTime<Utc>, Value, i64)> = store::sqlx::query_as(
            "SELECT j.id, j.session_id, j.kind, j.run_at_sim, j.payload, s.clock_offset_s
               FROM jobs j JOIN sandbox_sessions s ON s.id = j.session_id
              WHERE j.done_at IS NULL AND s.expires_at > now()
                AND j.run_at_sim <= now() + make_interval(secs => s.clock_offset_s)
              ORDER BY j.run_at_sim
              LIMIT 1
              FOR UPDATE OF j SKIP LOCKED",
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, session_id, kind, run_at, payload, offset)) = row else { break };
        let job = Job { id, session_id, kind, run_at, payload, now: store::sim_now(offset) };
        match jobs::run(&mut tx, &job, deps).await {
            Ok(next) => {
                match next {
                    Next::Done => store::sqlx::query("UPDATE jobs SET done_at = now() WHERE id = $1").bind(id),
                    Next::Later(at) => {
                        store::sqlx::query("UPDATE jobs SET run_at_sim = $2 WHERE id = $1").bind(id).bind(at)
                    }
                }
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            Err(e) => {
                tx.rollback().await?;
                // shortcut: lỗi thì thử lại sau 10 phút theo giờ sandbox, không giới hạn số lần; thêm cột attempts nếu cần.
                tracing::error!(job = %id, kind = %job.kind, error = %e, "job failed");
                store::sqlx::query("UPDATE jobs SET run_at_sim = run_at_sim + interval '10 minutes' WHERE id = $1")
                    .bind(id)
                    .execute(pool)
                    .await?;
            }
        }
        processed += 1;
    }
    Ok(processed)
}
