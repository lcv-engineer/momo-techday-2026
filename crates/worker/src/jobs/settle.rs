//! `settle_confirm_timeout`: hết 48 giờ xác nhận bảng số dư (BL §6.7, TS §7).

use chrono::{DateTime, Utc};
use domain::confirm::Readiness;
use serde_json::{json, Value};
use store::{sqlx::PgConnection, NewMessage};

use super::{uuid_field, Job, Next};

/// Không ai báo sai → đủ xác nhận, nhắn chủ quỹ bấm Tất toán. Bảng đã gửi lại (hạn khác) thì bỏ qua.
pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    let until: Option<DateTime<Utc>> = job.payload.get("until").and_then(Value::as_str).and_then(|s| s.parse().ok());
    let row: Option<(String, Option<DateTime<Utc>>, uuid::Uuid)> =
        store::sqlx::query_as("SELECT status, settle_until_sim, owner_id FROM funds WHERE id = $1 FOR UPDATE")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((status, Some(current), owner)) = row else { return Ok(Next::Done) };
    // DB giữ đến micro giây, payload có thể có nano giây.
    let same_round = until.is_some_and(|u| (u - current).num_milliseconds().abs() < 1_000);
    if status != "confirming" || !same_round {
        return Ok(Next::Done);
    }
    if store::settlement_readiness(conn, fund_id, job.now).await? == Readiness::Ready {
        let card = json!({ "type": "settlement", "fund_id": fund_id });
        let m = NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: Some(owner),
            text: "Hết 48 giờ, không ai báo sai bảng số dư. Người thiếu góp bù xong là mình tự hoàn tiền dư về ví từng người.",
            card: Some(card),
            draft: false,
            at_sim: job.now,
        };
        store::post_message(conn, m).await?;
        store::try_auto_settle(conn, fund_id, job.now, true).await?;
    }
    Ok(Next::Done)
}
