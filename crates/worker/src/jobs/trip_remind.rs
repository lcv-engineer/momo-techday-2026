//! `trip_remind`: nhắc giờ đi vào nhóm (quyết định 03/12). Không dời theo giờ yên lặng vì trễ là mất vé.

use serde_json::json;
use store::{sqlx::PgConnection, NewMessage};

use super::{uuid_field, Job, Next};

pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    let item = uuid_field(&job.payload, "plan_item_id")?;
    // Vé đã bị bỏ khỏi kế hoạch, hủy, hoặc quỹ đã đóng / hủy: không nhắc nữa.
    let live: Option<(bool,)> = store::sqlx::query_as(
        "SELECT f.status NOT IN ('cancelled', 'closed')
           FROM plan_items i JOIN funds f ON f.id = i.fund_id
          WHERE i.id = $1 AND i.fund_id = $2 AND i.status <> 'cancelled'",
    )
    .bind(item)
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    if live.is_none_or(|l| !l.0) {
        return Ok(Next::Done);
    }
    let text = job.payload.get("text").and_then(|t| t.as_str()).unwrap_or_default();
    let card = json!({ "type": "trip_remind", "plan_item_id": item, "depart_at": job.payload.get("depart_at") });
    store::post_message(
        conn,
        NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: None,
            text,
            card: Some(card),
            draft: false,
            at_sim: job.now,
        },
    )
    .await?;
    Ok(Next::Done)
}
