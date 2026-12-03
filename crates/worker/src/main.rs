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

#[cfg(test)]
mod tests {
    use super::*;
    use store::sqlx::Executor;

    const N: usize = 60;

    /// Hai worker không xử lý trùng một việc (TS §10, slide scale). Cần Postgres: đặt `DATABASE_URL`, thiếu thì bỏ qua.
    /// Test tạo database riêng rồi xóa, nên không đụng dữ liệu trong database ở `DATABASE_URL`.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn two_workers_never_run_the_same_job() {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("DATABASE_URL không đặt: bỏ qua test cần Postgres");
            return;
        };
        let admin = store::connect(&url).await.unwrap();
        let name = format!("worker_test_{}", Uuid::new_v4().simple());
        admin.execute(format!("CREATE DATABASE {name}").as_str()).await.unwrap();
        // shortcut: giả định URL dạng postgres://user:pass@host:port/db không có query, đổi tên database ở đoạn cuối.
        let pool = store::connect(&format!("{}/{name}", url.rsplit_once('/').unwrap().0)).await.unwrap();

        let result = run_scenario(&pool).await;

        pool.close().await;
        admin.execute(format!("DROP DATABASE {name} WITH (FORCE)").as_str()).await.unwrap();
        let (held_run, free_run, concurrent_total, done) = result;
        // Một worker đang giữ khóa việc đầu: worker kia bỏ qua việc đó, chạy N-1 việc còn lại.
        assert_eq!(held_run, N - 1);
        assert_eq!(free_run, 1);
        // Hai worker chạy song song: tổng số lần chạy đúng bằng số việc, không việc nào chạy hai lần.
        assert_eq!(concurrent_total, N);
        assert_eq!(done, 2 * N as i64);
    }

    async fn run_scenario(pool: &PgPool) -> (usize, usize, usize, i64) {
        store::migrate(pool).await.unwrap();
        let session = Uuid::new_v4();
        store::sqlx::query(
            "INSERT INTO sandbox_sessions (id, token, expires_at) VALUES ($1, $2, now() + interval '1 day')",
        )
        .bind(session)
        .bind(session.to_string())
        .execute(pool)
        .await
        .unwrap();
        let deps = || Deps { pool: pool.clone(), results: None };

        // Kind lạ: worker bỏ qua và đánh dấu xong, đủ để đếm số lần việc được lấy.
        schedule(pool, session).await;
        let mut held = pool.begin().await.unwrap();
        let first: (Uuid,) = store::sqlx::query_as("SELECT id FROM jobs ORDER BY run_at_sim LIMIT 1 FOR UPDATE")
            .fetch_one(&mut *held)
            .await
            .unwrap();
        let held_run = tick(pool, &deps()).await.unwrap();
        let still_open: Option<(Uuid,)> =
            store::sqlx::query_as("SELECT id FROM jobs WHERE id = $1 AND done_at IS NULL")
                .bind(first.0)
                .fetch_optional(pool)
                .await
                .unwrap();
        assert!(still_open.is_some(), "việc đang bị giữ khóa không được chạy");
        held.commit().await.unwrap();
        let free_run = tick(pool, &deps()).await.unwrap();

        schedule(pool, session).await;
        let (a, b) = (deps(), deps());
        let (p1, p2) = (pool.clone(), pool.clone());
        let (ra, rb) = tokio::join!(
            tokio::spawn(async move { tick(&p1, &a).await.unwrap() }),
            tokio::spawn(async move { tick(&p2, &b).await.unwrap() })
        );
        let done: (i64,) =
            store::sqlx::query_as("SELECT count(*) FROM jobs WHERE done_at IS NOT NULL").fetch_one(pool).await.unwrap();
        (held_run, free_run, ra.unwrap() + rb.unwrap(), done.0)
    }

    async fn schedule(pool: &PgPool, session: Uuid) {
        let mut conn = pool.acquire().await.unwrap();
        for i in 0..N {
            let at = Utc::now() - chrono::Duration::seconds(i as i64 + 1);
            store::schedule_job(&mut conn, session, None, "test_noop", at, serde_json::json!({})).await.unwrap();
        }
    }
}
