//! `/pay/:code`: trang góp không cần đăng nhập, mở bằng QR trên điện thoại thật (tech spec §6).
//! Mô phỏng một chuyển khoản ngân hàng vào quỹ, khớp nghĩa vụ theo mã.
//!
//! Giới hạn 30 request/phút mỗi mã khi có `RATE_LIMIT_TABLE` (TS §6, §13).
//! Turnstile (TS §13) bật khi có `TURNSTILE_SECRET`; mã 80 bit ngẫu nhiên, hết hạn cùng sandbox.

use axum::{
    extract::{Path, State},
    Json,
};
use domain::{AccountId, Amount};
use serde::Deserialize;
use serde_json::{json, Value};
use store::{sqlx::PgConnection, NewTransfer};
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiResult},
    rate_limit::PAY_LIMIT,
    routes::funds::PAID_SQL,
    state::AppState,
};

struct Target {
    obligation_id: Uuid,
    fund_id: Uuid,
    session_id: Uuid,
    clock_offset_s: i64,
    fund_account: Uuid,
    fund_title: String,
    fund_status: String,
    member: String,
    due: i64,
    paid: i64,
}

type TargetRow = (Uuid, Uuid, Uuid, i64, Uuid, String, String, String, i64, i64);

/// Kiểm dạng mã rồi mới đếm tần suất, để chuỗi rác không tốn lượt ghi DynamoDB.
async fn admit(state: &AppState, code: &str) -> ApiResult<()> {
    if code.len() != 20 || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::NotFound("mã góp không hợp lệ"));
    }
    if !state.limiter.allow(&format!("pay#{}", code.to_uppercase()), PAY_LIMIT).await {
        return Err(ApiError::TooManyRequests);
    }
    Ok(())
}

async fn find(conn: &mut PgConnection, code: &str, lock: bool) -> ApiResult<Target> {
    let sql = format!(
        "SELECT o.id, f.id, f.session_id, s.clock_offset_s, f.account_id, f.title, f.status, u.display_name,
                o.amount_due, {PAID_SQL}
           FROM obligations o
           JOIN periods pe ON pe.id = o.period_id
           JOIN funds f ON f.id = pe.fund_id
           JOIN sandbox_sessions s ON s.id = f.session_id
           JOIN users u ON u.id = o.user_id
          WHERE o.pay_code = $1 AND o.parent_id IS NULL AND s.expires_at > now()
            AND NOT EXISTS (SELECT 1 FROM fund_members m
                             WHERE m.fund_id = f.id AND m.user_id = o.user_id AND m.left_at IS NOT NULL)
          {}",
        if lock { "FOR UPDATE OF o" } else { "" }
    );
    let row: Option<TargetRow> =
        store::sqlx::query_as(&sql).bind(code.to_uppercase()).fetch_optional(&mut *conn).await?;
    let (obligation_id, fund_id, session_id, clock_offset_s, fund_account, fund_title, fund_status, member, due, paid) =
        row.ok_or(ApiError::NotFound("mã góp không hợp lệ hoặc đã hết hạn"))?;
    Ok(Target {
        obligation_id,
        fund_id,
        session_id,
        clock_offset_s,
        fund_account,
        fund_title,
        fund_status,
        member,
        due,
        paid,
    })
}

fn view(t: &Target) -> Value {
    json!({
        "fund_title": t.fund_title, "member": t.member, "amount_due": t.due, "paid": t.paid,
        "remaining": (t.due - t.paid).max(0), "simulated": true,
    })
}

/// `GET /pay/:code`
pub async fn show(State(state): State<AppState>, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    admit(&state, &code).await?;
    let mut conn = state.pool.acquire().await?;
    Ok(Json(view(&find(&mut conn, &code, false).await?)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitReq {
    amount: Amount,
    #[serde(default)]
    payer_name: String,
    idempotency_key: String,
    #[serde(default)]
    turnstile_token: Option<String>,
}

/// `POST /pay/:code`: tiền đi từ "ngân hàng" (tài khoản hệ thống của sandbox) vào quỹ.
pub async fn submit(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Json(req): Json<SubmitReq>,
) -> ApiResult<Json<Value>> {
    if req.idempotency_key.len() < 8 || req.idempotency_key.len() > 100 {
        return Err(ApiError::BadRequest("idempotency_key phải dài 8–100 ký tự".into()));
    }
    let payer_name: String = req.payer_name.trim().chars().take(100).collect();
    admit(&state, &code).await?;
    state.turnstile.check(req.turnstile_token.as_deref()).await?;
    let mut tx = state.pool.begin().await?;
    let t = find(&mut tx, &code, true).await?;
    if !matches!(t.fund_status.as_str(), "collecting" | "spending" | "confirming") {
        return Err(ApiError::Conflict("quỹ không còn nhận góp"));
    }

    let (bank,): (Uuid,) =
        store::sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
            .bind(t.session_id)
            .fetch_one(&mut *tx)
            .await?;
    let key = format!("{}:pay:{}:{}", t.session_id, t.obligation_id, req.idempotency_key);
    let now = store::sim_now(t.clock_offset_s);
    let tx_id = store::execute_transfer(
        &mut tx,
        NewTransfer {
            session_id: t.session_id,
            from: AccountId(bank),
            to: AccountId(t.fund_account),
            amount: req.amount,
            memo: &code.to_uppercase(),
            kind: "topup",
            idempotency_key: &key,
            at_sim: now,
            skip_funds_check: true,
        },
    )
    .await?;
    // Gửi lại cùng key: execute_transfer trả giao dịch cũ, không ghi thêm payment.
    store::sqlx::query(
        "INSERT INTO payments (id, fund_id, source, amount, memo, payer_name, tx_id, obligation_id, match, created_at_sim)
         SELECT $1, $2, 'bank_qr', $3, $4, $5, $6, $7, 'code', $8
          WHERE NOT EXISTS (SELECT 1 FROM payments WHERE tx_id = $6)",
    )
    .bind(Uuid::new_v4())
    .bind(t.fund_id)
    .bind(req.amount.vnd())
    .bind(code.to_uppercase())
    .bind(&payer_name)
    .bind(tx_id)
    .bind(t.obligation_id)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    store::queue_purchase_check(&mut tx, t.session_id, t.fund_id, now).await?;
    let after = find(&mut tx, &code, false).await?;
    tx.commit().await?;
    Ok(Json(view(&after)))
}
