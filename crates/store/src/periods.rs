//! Kỳ góp và phần góp (nghĩa vụ) của từng người.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{schedule::period_remind_times, schedule_job, StoreError};

/// Tiền đã được tính cho một nghĩa vụ `o`: tiền mặt chỉ tính khi người góp đã xác nhận (BL §6.3).
pub const PAID_SQL: &str = "COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.obligation_id = o.id
                                AND (p.source <> 'cash' OR p.cash_state = 'confirmed')), 0)::BIGINT";

/// Mã góp ngẫu nhiên 20 ký tự (80 bit), dùng cho QR `/pay/:code`.
pub fn new_pay_code() -> String {
    Uuid::new_v4().simple().to_string()[..20].to_uppercase()
}

/// Mở kỳ góp `no` của quỹ du lịch: mỗi thành viên phải góp `monthly` trừ tín dụng (phần đã góp dư), lên lịch nhắc.
/// Trả về số nghĩa vụ đã tạo. Kỳ đã có thì không tạo lại.
#[allow(clippy::too_many_arguments)]
pub async fn open_trip_period(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    no: i32,
    due: DateTime<Utc>,
    monthly: i64,
    now: DateTime<Utc>,
) -> Result<usize, StoreError> {
    let period_id = Uuid::new_v4();
    let inserted = sqlx::query(
        "INSERT INTO periods (id, fund_id, no, due_at_sim) VALUES ($1,$2,$3,$4) ON CONFLICT (fund_id, no) DO NOTHING",
    )
    .bind(period_id)
    .bind(fund_id)
    .bind(no)
    .bind(due)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Ok(0);
    }
    // Hết hạn kỳ: kiểm tiến độ quỹ và người trễ 2 kỳ (TS §7 `progress_check`, `pact_late`).
    schedule_job(
        conn,
        session_id,
        Some(fund_id),
        "progress_check",
        due,
        serde_json::json!({ "fund_id": fund_id, "no": no }),
    )
    .await?;
    // Tín dụng = đã góp (được tính) − đã phải góp ở các kỳ trước.
    // Kỳ 1 của quỹ chuyến sau: `carry` = tiền mang từ chuyến trước (+) hoặc phần trừ vào chuyến này (−).
    let rows: Vec<(Uuid, i64, i64)> = sqlx::query_as(&format!(
        "SELECT m.user_id,
                COALESCE((SELECT SUM({PAID_SQL}) - SUM(o.amount_due) FROM obligations o JOIN periods pe ON pe.id = o.period_id
                           WHERE pe.fund_id = m.fund_id AND o.user_id = m.user_id AND o.parent_id IS NULL), 0)::BIGINT,
                CASE WHEN $2 = 1 THEN m.carry ELSE 0 END
           FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id"
    ))
    .bind(fund_id)
    .bind(no)
    .fetch_all(&mut *conn)
    .await?;
    let mut created = 0;
    for (user_id, credit, carry) in rows {
        let amount = monthly - credit.max(0) + (-carry).max(0);
        if amount <= 0 {
            continue;
        }
        let ob_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO obligations (id, period_id, user_id, amount_due, due_at_sim, pay_code) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(ob_id)
        .bind(period_id)
        .bind(user_id)
        .bind(amount)
        .bind(due)
        .bind(new_pay_code())
        .execute(&mut *conn)
        .await?;
        if carry > 0 {
            // Tiền đã nằm trong quỹ từ lúc tạo (chuyển từ chuyến trước), nên không có giao dịch mới.
            sqlx::query(
                "INSERT INTO payments (id, fund_id, source, amount, memo, payer_user_id, obligation_id, match, created_at_sim)
                 VALUES ($1,$2,'carry',$3,'giữ từ chuyến trước',$4,$5,'code',$6)",
            )
            .bind(Uuid::new_v4())
            .bind(fund_id)
            .bind(carry)
            .bind(user_id)
            .bind(ob_id)
            .bind(now)
            .execute(&mut *conn)
            .await?;
        }
        for (i, at) in period_remind_times(due, now).into_iter().enumerate() {
            let payload = serde_json::json!({ "obligation_id": ob_id, "n": i + 1 });
            schedule_job(conn, session_id, Some(fund_id), "remind", at, payload).await?;
        }
        created += 1;
    }
    Ok(created)
}
