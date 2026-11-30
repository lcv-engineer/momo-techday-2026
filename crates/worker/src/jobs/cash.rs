//! `cash_reminder`: nhắc người góp xác nhận tiền mặt (BL §6.3).

use serde_json::json;
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use super::{quiet_until, superseded, uuid_field, Job, Next};

/// Nhắc xác nhận tiền mặt tối đa 2 lần (BL §6.3, §13).
const MAX_CASH_REMINDERS: i32 = 2;

/// `cash_reminder`: nhắc người góp xác nhận tiền mặt, tối đa 2 lần. Không bao giờ tự tính khoản chưa xác nhận.
pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let payment_id = uuid_field(&job.payload, "payment_id")?;
    if superseded(conn, job, "payment_id", payment_id).await? {
        return Ok(Next::Done);
    }
    type CashRow = (Uuid, Option<Uuid>, Option<String>, i32, i64, String);
    let row: Option<CashRow> = store::sqlx::query_as(
        "SELECT p.fund_id, p.payer_user_id, p.cash_state, p.cash_reminders, p.amount, f.title
           FROM payments p JOIN funds f ON f.id = p.fund_id WHERE p.id = $1 FOR UPDATE OF p",
    )
    .bind(payment_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, Some(payer), state, sent, amount, title)) = row else { return Ok(Next::Done) };
    if state.as_deref() != Some("pending") || sent >= MAX_CASH_REMINDERS {
        return Ok(Next::Done);
    }
    if let Some(at) = quiet_until(job.now) {
        return Ok(Next::Later(at));
    }
    let text = format!(
        "Nhắc bạn: chủ quỹ đã ghi bạn đưa {} tiền mặt cho quỹ \u{201c}{title}\u{201d}. Bạn xác nhận giúp để khoản này được tính nhé.",
        fmt_vnd(amount)
    );
    let card = json!({ "type": "cash_confirm", "payment_id": payment_id, "amount": amount });
    store::post_message(
        conn,
        NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: Some(payer),
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: job.now,
        },
    )
    .await?;
    store::sqlx::query("UPDATE payments SET cash_reminders = cash_reminders + 1 WHERE id = $1")
        .bind(payment_id)
        .execute(&mut *conn)
        .await?;
    Ok(Next::Done)
}
