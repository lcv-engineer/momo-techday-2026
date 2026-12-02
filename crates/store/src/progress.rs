//! Sau mỗi hạn kỳ góp của quỹ du lịch (BL §7.2, §7.3; TS §7 `progress_check`, `pact_late`):
//! - Đã tích dưới `alert_pct`% số lẽ ra phải có → báo nhóm "quỹ đang chậm", không nêu tên ai.
//! - Có giao kèo và một người trễ 2 kỳ liên tiếp (không chia đợt / lùi hạn) → hỏi riêng "còn đi không?",
//!   kèm chia đợt / lùi hạn. Agent không tự đưa ai ra khỏi kèo.

use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{fmt_vnd, post_message, NewMessage, StoreError, PAID_SQL};

/// Chạy cho kỳ `no` (đã tới hạn). Trả về (có báo chậm không, số người được hỏi riêng).
pub async fn progress_check(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    no: i32,
    now: DateTime<Utc>,
) -> Result<(bool, usize), StoreError> {
    let row: Option<(String, String, i32, bool, String)> = sqlx::query_as(
        "SELECT f.status, f.title, t.alert_pct, t.pact IS NOT NULL, COALESCE(t.destination, '')
           FROM funds f JOIN trips t ON t.fund_id = f.id WHERE f.id = $1",
    )
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((status, title, alert_pct, has_pact, destination)) = row else { return Ok((false, 0)) };
    if status != "collecting" {
        return Ok((false, 0));
    }
    let sql = format!(
        "SELECT COALESCE(SUM(o.amount_due) FILTER (WHERE pe.due_at_sim <= $2), 0)::BIGINT,
                COALESCE(SUM({PAID_SQL}), 0)::BIGINT
           FROM obligations o JOIN periods pe ON pe.id = o.period_id
          WHERE pe.fund_id = $1 AND o.parent_id IS NULL AND NOT pe.shortfall"
    );
    let (expected, collected): (i64, i64) = sqlx::query_as(&sql).bind(fund_id).bind(now).fetch_one(&mut *conn).await?;
    let slow = expected > 0 && collected * 100 < expected * i64::from(alert_pct);
    if slow {
        let text = format!(
            "Quỹ \u{201c}{title}\u{201d} đang chậm {} so với kế hoạch (đã có {} / lẽ ra {}). Ai chưa góp kỳ này sẽ được nhắc riêng.",
            fmt_vnd(expected - collected),
            fmt_vnd(collected),
            fmt_vnd(expected)
        );
        let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
        post_message(conn, m).await?;
    }
    if !has_pact || no < 2 {
        return Ok((slow, 0));
    }
    // Trễ cả kỳ `no` và kỳ `no - 1`, không chọn chia đợt / lùi hạn: hỏi riêng một lần cho kỳ này.
    let sql = format!(
        "SELECT o.user_id, o.id, o.amount_due - {PAID_SQL}
           FROM obligations o JOIN periods pe ON pe.id = o.period_id
           JOIN fund_members m ON m.fund_id = pe.fund_id AND m.user_id = o.user_id AND m.left_at IS NULL
          WHERE pe.fund_id = $1 AND pe.no = $2 AND o.parent_id IS NULL AND o.arrangement IS NULL
            AND o.amount_due > {PAID_SQL}
            AND EXISTS (SELECT 1 FROM obligations p JOIN periods pp ON pp.id = p.period_id
                         WHERE pp.fund_id = $1 AND pp.no = $2 - 1 AND p.user_id = o.user_id AND p.parent_id IS NULL
                           AND p.arrangement IS NULL
                           AND p.amount_due > COALESCE((SELECT SUM(x.amount) FROM payments x WHERE x.obligation_id = p.id
                                  AND (x.source <> 'cash' OR x.cash_state = 'confirmed')), 0))"
    );
    let late: Vec<(Uuid, Uuid, i64)> = sqlx::query_as(&sql).bind(fund_id).bind(no).fetch_all(&mut *conn).await?;
    for (user, obligation_id, remaining) in &late {
        let text = format!(
            "Bạn đang trễ 2 kỳ góp liên tiếp của chuyến {destination}. Bạn còn đi không? Đang kẹt thì chọn chia đợt hoặc lùi hạn; \
             không đi nữa thì bấm \u{201c}Rút khỏi chuyến\u{201d} ở tab Quỹ. Tin này chỉ bạn thấy."
        );
        let card = json!({ "type": "remind", "obligation_id": obligation_id, "remaining": remaining,
                           "due_at_sim": now, "actions": ["pay", "need_time"] });
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(*user),
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    Ok((slow, late.len()))
}
