//! `purchase_ready` (BL §7.5): quỹ du lịch đủ tiền cho hạng mục kế tiếp → báo nhóm, gửi chủ quỹ nút đặt.
//!
//! Thứ tự (quyết định 30/11): chỗ ở → đi lại → vui chơi. Chỉ xét hạng mục đầu tiên chưa mua; mỗi hạng mục báo một lần.

use domain::AccountId;
use serde_json::json;
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use super::{uuid_field, Job, Next};

type FundRow = (String, String, Uuid, Uuid);
type ItemRow = (Uuid, String, i64, Option<chrono::DateTime<chrono::Utc>>);

pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    let fund: Option<FundRow> =
        store::sqlx::query_as("SELECT kind, status, owner_id, account_id FROM funds WHERE id = $1")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((kind, status, owner, account)) = fund else { return Ok(Next::Done) };
    // Tiền vào quỹ lúc đang tất toán = người thiếu góp bù: đủ hết thì tự hoàn tiền dư (03/12).
    if status == "confirming" {
        store::try_auto_settle(conn, fund_id, job.now, false).await?;
        return Ok(Next::Done);
    }
    if kind != "trip" || (status != "collecting" && status != "spending") {
        return Ok(Next::Done);
    }
    // Quỹ đủ tiền mua hết các món đặt được còn lại (quyết định 03/12): gửi chủ quỹ một thẻ "Mua tất cả vé", xác nhận
    // một lần là agent mua hết và xuất vé cho từng người. Chưa đủ hết thì báo từng món như cũ.
    let (left, total, open): (i64, i64, bool) = store::sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(est_amount), 0)::BIGINT,
                EXISTS (SELECT 1 FROM proposals WHERE fund_id = $1 AND intent = 'buy_all' AND status = 'pending')
           FROM plan_items WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NOT NULL",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    if left > 0 && !open && store::balance(conn, AccountId(account)).await? >= total {
        let text = format!(
            "Quỹ đã đủ tiền mua tất cả {left} món đặt được ({}): vé đi lại, chỗ ở, vé vào cổng. Bấm xác nhận, mình mua hết và gửi vé cho từng người.",
            fmt_vnd(total)
        );
        let payload = json!({ "fund_id": fund_id, "total": total, "count": left });
        store::owner_proposal(conn, job.session_id, fund_id, owner, "buy_all", payload, &text, job.now).await?;
        let group =
            format!("Quỹ đã đủ tiền mua tất cả vé ({}). Chờ chủ quỹ xác nhận là agent mua hết.", fmt_vnd(total));
        store::post_message(
            conn,
            NewMessage {
                session_id: job.session_id,
                fund_id,
                to_user: None,
                text: &group,
                card: None,
                draft: false,
                at_sim: job.now,
            },
        )
        .await?;
        store::sqlx::query(
            "UPDATE plan_items SET ready_notified_at = $2 WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NOT NULL",
        )
        .bind(fund_id)
        .bind(job.now)
        .execute(&mut *conn)
        .await?;
        return Ok(Next::Done);
    }
    let item: Option<ItemRow> = store::sqlx::query_as(&format!(
        "SELECT id, name, est_amount, ready_notified_at FROM plan_items
          WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NOT NULL
          ORDER BY {}, est_amount DESC LIMIT 1 FOR UPDATE",
        store::PURCHASE_ORDER_SQL
    ))
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((item_id, name, amount, notified)) = item else { return Ok(Next::Done) };
    if notified.is_some() || store::balance(conn, AccountId(account)).await? < amount {
        return Ok(Next::Done);
    }
    let group = format!("Quỹ đã đủ tiền đặt {name} rồi, giá đang {} (giả lập).", fmt_vnd(amount));
    let private = format!("Đủ tiền đặt {name}: {}. Bấm để đặt bằng tiền quỹ.", fmt_vnd(amount));
    let card = json!({ "type": "purchase_ready", "plan_item_id": item_id, "name": name, "amount": amount });
    for (to_user, text, card) in [(None, group.as_str(), None), (Some(owner), private.as_str(), Some(card))] {
        store::post_message(
            conn,
            NewMessage { session_id: job.session_id, fund_id, to_user, text, card, draft: false, at_sim: job.now },
        )
        .await?;
    }
    store::sqlx::query("UPDATE plan_items SET ready_notified_at = $2 WHERE id = $1")
        .bind(item_id)
        .bind(job.now)
        .execute(&mut *conn)
        .await?;
    Ok(Next::Done)
}
