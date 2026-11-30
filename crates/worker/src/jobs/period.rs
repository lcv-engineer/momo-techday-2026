//! `period_open`: mở kỳ góp tháng kế tiếp của quỹ du lịch (BL §7.2).

use anyhow::Context;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use store::sqlx::PgConnection;

use super::{uuid_field, Job, Next};

/// `period_open` (BL §7.2): mở kỳ góp kế tiếp của quỹ du lịch, trừ tín dụng, lên lịch nhắc;
/// rồi hẹn mở kỳ sau nữa nếu ngày góp kế tiếp còn trước hạn chốt.
pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    let no = job.payload.get("no").and_then(Value::as_i64).context("payload thiếu no")? as i32;
    let monthly = job.payload.get("monthly").and_then(Value::as_i64).context("payload thiếu monthly")?;
    let due: DateTime<Utc> = job
        .payload
        .get("due_at")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .context("payload thiếu due_at")?;
    let row: Option<(String, Option<DateTime<Utc>>)> =
        store::sqlx::query_as("SELECT status, deadline_sim FROM funds WHERE id = $1 FOR UPDATE")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((status, Some(lock))) = row else { return Ok(Next::Done) };
    if status != "collecting" {
        return Ok(Next::Done);
    }
    store::open_trip_period(conn, job.session_id, fund_id, no, due, monthly, job.now).await?;
    if let Some(next) = store::collect_dates(due, lock).first() {
        let payload = json!({ "fund_id": fund_id, "no": no + 1, "due_at": next, "monthly": monthly });
        store::schedule_job(conn, job.session_id, Some(fund_id), "period_open", due, payload).await?;
    }
    Ok(Next::Done)
}
