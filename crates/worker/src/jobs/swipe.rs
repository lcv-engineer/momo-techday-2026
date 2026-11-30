//! `allowance` (07:00 mỗi ngày khi đang đi, BL §7.6) và `swipe_expire` (khoản quẹt vượt hạn mức hết 15 phút chờ duyệt).

use super::{uuid_field, Job, Next};
use serde_json::json;
use store::sqlx::PgConnection;

/// Báo ngân sách sống rồi hẹn 07:00 sáng hôm sau; chuyến hết pha đang đi thì dừng.
pub(super) async fn allowance(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    if store::announce_allowance(conn, job.session_id, fund_id, job.now).await? {
        let next = store::next_morning(job.now);
        store::schedule_job(conn, job.session_id, Some(fund_id), "allowance", next, json!({ "fund_id": fund_id }))
            .await?;
    }
    Ok(Next::Done)
}

pub(super) async fn expire(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let expense_id = uuid_field(&job.payload, "expense_id")?;
    store::expire_swipe(conn, expense_id, job.now).await?;
    Ok(Next::Done)
}
