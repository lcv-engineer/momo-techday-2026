//! Mua dịch vụ bằng tiền quỹ (BL §7.5, D13): báo "đủ tiền đặt", mua hạng mục trong kế hoạch.
//!
//! Danh mục và giá là giả lập: tiền đi từ tài khoản quỹ sang tài khoản hệ thống của sandbox (nhà cung cấp mô phỏng).

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{execute_transfer, fmt_vnd, post_message, schedule_job, NewMessage, NewTransfer, StoreError};
use domain::{AccountId, Amount};

/// Thứ tự báo "đủ tiền đặt" (quyết định 30/11): chỗ ở → đi lại → vui chơi.
pub const PURCHASE_ORDER_SQL: &str =
    "CASE category WHEN 'stay' THEN 1 WHEN 'transport' THEN 2 WHEN 'activity' THEN 3 ELSE 4 END";

/// Hẹn một lần kiểm `purchase_ready` sau khi tiền vào quỹ; đã có lần chờ thì không thêm.
pub async fn queue_purchase_check(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let pending: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM jobs WHERE kind = 'purchase_ready' AND fund_id = $1 AND done_at IS NULL LIMIT 1")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    if pending.is_none() {
        schedule_job(conn, session_id, Some(fund_id), "purchase_ready", now, json!({ "fund_id": fund_id })).await?;
    }
    Ok(())
}

/// Tổng tiền quỹ đã chi cho cùng người nhận trong 24 giờ trước `now` (chống chia nhỏ, BL §6.5).
/// Khoản thành viên ứng tiền túi không tính: tiền đó không đi ra từ quỹ.
pub async fn same_payee_24h(
    conn: &mut PgConnection,
    fund_id: Uuid,
    merchant: &str,
    now: DateTime<Utc>,
) -> Result<i64, StoreError> {
    let (sum,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(amount), 0)::BIGINT FROM expenses
          WHERE fund_id = $1 AND lower(merchant) = lower($2) AND payer = 'fund' AND status = 'paid'
            AND created_at_sim > $3",
    )
    .bind(fund_id)
    .bind(merchant)
    .bind(now - Duration::hours(24))
    .fetch_one(&mut *conn)
    .await?;
    Ok(sum)
}

type ItemRow = (Uuid, Uuid, Uuid, String, String, i64, String, String);

/// Mua một hạng mục `planned` bằng tiền quỹ: chuyển tiền, ghi khoản chi, đánh dấu đã mua, báo nhóm.
/// Quỹ không đủ tiền → `StoreError::Ledger`. Hạng mục đã mua hoặc đã hủy → `StoreError::State`.
pub async fn purchase_plan_item(
    conn: &mut PgConnection,
    item_id: Uuid,
    by_user: Uuid,
    now: DateTime<Utc>,
) -> Result<Uuid, StoreError> {
    let row: Option<ItemRow> = sqlx::query_as(
        "SELECT f.id, f.session_id, f.account_id, i.name, i.category, i.est_amount, i.status, f.status
           FROM plan_items i JOIN funds f ON f.id = i.fund_id WHERE i.id = $1 FOR UPDATE OF i",
    )
    .bind(item_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (fund_id, session_id, fund_account, name, category, amount, item_status, fund_status) =
        row.ok_or(StoreError::State("không tìm thấy hạng mục"))?;
    if item_status != "planned" {
        return Err(StoreError::State("hạng mục đã mua hoặc đã hủy"));
    }
    if fund_status != "collecting" && fund_status != "spending" {
        return Err(StoreError::State("quỹ chưa lập hoặc đã đóng"));
    }
    if let Some(why) = purchase_blocker(conn, item_id, now).await? {
        return Err(StoreError::State(why));
    }
    let (provider,): (Uuid,) =
        sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
            .bind(session_id)
            .fetch_one(&mut *conn)
            .await?;
    let tx_id = execute_transfer(
        conn,
        NewTransfer {
            session_id,
            from: AccountId(fund_account),
            to: AccountId(provider),
            amount: Amount::new(amount)?,
            memo: &name,
            kind: "transfer",
            idempotency_key: &format!("{session_id}:purchase:{item_id}"),
            at_sim: now,
            skip_funds_check: false,
        },
    )
    .await?;
    let expense_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO expenses (id, fund_id, created_by, payer, amount, category, merchant, no_receipt_reason,
                               plan_item_id, status, tx_id, created_at_sim)
         VALUES ($1,$2,$3,'fund',$4,$5,$6,'mua trong ví, có vé điện tử',$7,'paid',$8,$9)",
    )
    .bind(expense_id)
    .bind(fund_id)
    .bind(by_user)
    .bind(amount)
    .bind(&category)
    .bind(&name)
    .bind(item_id)
    .bind(tx_id)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE plan_items SET status = 'purchased', expense_id = $2 WHERE id = $1")
        .bind(item_id)
        .bind(expense_id)
        .execute(&mut *conn)
        .await?;
    // Vé điện tử riêng cho từng người (quyết định 03/12): xem ở "Vé của tôi".
    let issued = crate::issue_tickets(conn, fund_id, item_id, now).await?;
    let text = if issued > 0 {
        format!("Đã mua {name} bằng tiền quỹ: {}. Vé của từng người ở mục Vé của tôi.", fmt_vnd(amount))
    } else {
        format!("Đã mua {name} bằng tiền quỹ: {}.", fmt_vnd(amount))
    };
    let card = json!({ "type": "purchased", "plan_item_id": item_id, "name": name, "amount": amount });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    // Mua hết các món đặt được (bằng bất kỳ đường nào: chủ quỹ bấm, tự mua lúc chốt) → thẻ "Mua tất cả vé" còn chờ
    // không còn việc gì: đóng lại để không treo ở "Việc chờ bạn duyệt" (03/12).
    sqlx::query(
        "UPDATE proposals SET status = 'confirmed'
          WHERE fund_id = $1 AND intent = 'buy_all' AND status = 'pending'
            AND NOT EXISTS (SELECT 1 FROM plan_items
                             WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NOT NULL)",
    )
    .bind(fund_id)
    .execute(&mut *conn)
    .await?;
    // Số dư đổi: kiểm lại hạng mục kế tiếp.
    queue_purchase_check(conn, session_id, fund_id, now).await?;
    Ok(expense_id)
}

/// Lý do một món không còn mua được vì thời điểm chuyến (quyết định 03/12): vé chiều đi khi chuyến đã bắt đầu hoặc đã
/// qua giờ khởi hành; vé chiều về khi đã qua giờ khởi hành của nó. Món khác (chỗ ở, vé tham quan) không hết hạn ở đây.
pub async fn purchase_blocker(
    conn: &mut PgConnection,
    item_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<&'static str>, StoreError> {
    type Row = (Option<String>, Option<i32>, Option<i32>, Option<DateTime<Utc>>, i32, String, String);
    let row: Option<Row> = sqlx::query_as(
        "SELECT c.direction, c.depart_min, c.travel_min, t.depart_sim, t.days, t.phase, c.kind
           FROM plan_items i JOIN service_catalog c ON c.id = i.catalog_id JOIN trips t ON t.fund_id = i.fund_id
          WHERE i.id = $1",
    )
    .bind(item_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((Some(dir), Some(dep), travel, Some(depart), days, phase, kind)) = row else { return Ok(None) };
    if dir == "out" && matches!(phase.as_str(), "traveling" | "settling" | "closed") {
        return Ok(Some("chuyến đã bắt đầu, không còn mua vé chiều đi"));
    }
    let day = crate::schedule::vn_time(depart).date_naive();
    let (at, ..) =
        crate::trip_remind::trip_times(day, &dir, dep.into(), travel.unwrap_or(0).into(), days.into(), &kind);
    Ok((now >= at).then_some("đã quá giờ khởi hành, không còn mua vé này"))
}
