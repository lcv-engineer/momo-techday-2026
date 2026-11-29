//! Hàng đợi việc theo lịch cho worker (bảng `jobs`, TS §7).

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::StoreError;

/// Lên lịch một việc cho worker (TS §7).
pub async fn schedule_job(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Option<Uuid>,
    kind: &str,
    run_at_sim: DateTime<Utc>,
    payload: serde_json::Value,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO jobs (id, session_id, fund_id, kind, run_at_sim, payload) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(Uuid::new_v4())
        .bind(session_id)
        .bind(fund_id)
        .bind(kind)
        .bind(run_at_sim)
        .bind(payload)
        .execute(&mut *conn)
        .await?;
    Ok(())
}
