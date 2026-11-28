//! Xem quỹ và góp từ ví (tech spec §6).
//!
//! Quyền xem (TS §4): ai chưa đóng chỉ chủ quỹ thấy; mã góp chỉ chính người đó thấy;
//! người khác chỉ thấy tiến độ, danh sách đã đóng và "đang hoàn thành phần góp".

use axum::{
    extract::{Path, State},
    Json,
};
use domain::{
    obligation::{self, Arrangement, Status},
    AccountId, Amount,
};
use serde::Deserialize;
use serde_json::{json, Value};
use store::NewTransfer;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

/// Tiền đã được tính cho một nghĩa vụ: tiền mặt chỉ tính khi người góp đã xác nhận (BL §6.3).
pub const PAID_SQL: &str = "COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.obligation_id = o.id
                                AND (p.source <> 'cash' OR p.cash_state = 'confirmed')), 0)::BIGINT";

fn arrangement(s: Option<&str>) -> Option<Arrangement> {
    match s {
        Some("installment") => Some(Arrangement::Installment),
        Some("deferred") => Some(Arrangement::Deferred),
        _ => None,
    }
}

type FundRow = (String, String, String, Uuid, Uuid, Option<chrono::DateTime<chrono::Utc>>, String);
type ObRow = (Uuid, Uuid, String, i64, Option<String>, String, i64);

/// `GET /funds/:id`
pub async fn get(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let fund: Option<FundRow> = store::sqlx::query_as(
        "SELECT f.title, f.occasion, f.status, f.owner_id, f.account_id, f.deadline_sim, m.role
               FROM funds f JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3
              WHERE f.id = $1 AND f.session_id = $2",
    )
    .bind(id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *conn)
    .await?;
    let (title, occasion, status, owner_id, account_id, deadline, my_role) =
        fund.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    let is_owner = owner_id == ctx.user.0;
    let balance = store::balance(&mut conn, AccountId(account_id)).await?;

    let rows: Vec<ObRow> = store::sqlx::query_as(&format!(
        "SELECT o.id, o.user_id, u.display_name, o.amount_due, o.arrangement, o.pay_code, {PAID_SQL}
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN users u ON u.id = o.user_id
          WHERE pe.fund_id = $1 ORDER BY u.display_name"
    ))
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;

    let mut target = 0;
    let mut collected = 0;
    let mut paid_names = vec![];
    let mut in_progress = vec![];
    let mut unpaid = vec![];
    let mut mine = Value::Null;
    for (ob_id, user_id, name, due, arr, pay_code, paid) in rows {
        target += due;
        collected += paid;
        let st = obligation::status(due, paid, arrangement(arr.as_deref()));
        match st {
            Status::Paid | Status::Over => paid_names.push(json!(name)),
            Status::InProgress => in_progress.push(json!(name)),
            Status::Unpaid | Status::Partial => {
                if is_owner {
                    unpaid.push(json!({ "name": name, "status": st, "remaining": due - paid }))
                }
            }
        }
        if user_id == ctx.user.0 {
            mine = json!({
                "obligation_id": ob_id, "amount_due": due, "paid": paid, "status": st,
                "credit": obligation::credit(due, paid), "pay_code": pay_code, "arrangement": arr,
            });
        }
    }

    let mut out = json!({
        "id": id, "title": title, "occasion": occasion, "status": status, "deadline_sim": deadline,
        "my_role": my_role, "balance": balance, "target": target, "collected": collected,
        "paid": paid_names, "in_progress": in_progress, "mine": mine,
    });
    if is_owner {
        out["unpaid"] = Value::Array(unpaid);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayReq {
    /// Client sinh một lần cho mỗi lần bấm "Góp"; gửi lại không bị trừ hai lần.
    idempotency_key: String,
}

/// `POST /obligations/:id/pay`: góp phần còn thiếu của chính mình từ ví vào quỹ.
pub async fn pay_obligation(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<PayReq>,
) -> ApiResult<Json<Value>> {
    if req.idempotency_key.len() < 8 || req.idempotency_key.len() > 100 {
        return Err(ApiError::BadRequest("idempotency_key phải dài 8–100 ký tự".into()));
    }
    let key = format!("{}:ob:{}", ctx.session.id, req.idempotency_key);
    let mut tx = state.pool.begin().await?;

    let row: Option<(Uuid, i64, String, Uuid, String, i64)> = store::sqlx::query_as(&format!(
        "SELECT o.user_id, o.amount_due, o.pay_code, f.account_id, f.status, {PAID_SQL}
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN funds f ON f.id = pe.fund_id
          WHERE o.id = $1 AND f.session_id = $2
          FOR UPDATE OF o"
    ))
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (owner, due, pay_code, fund_account, fund_status, paid) =
        row.ok_or(ApiError::NotFound("không tìm thấy nghĩa vụ góp"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy nghĩa vụ góp"));
    }

    // Gửi lại cùng key: trả kết quả cũ, không chuyển thêm.
    let done: Option<(Uuid,)> = store::sqlx::query_as("SELECT id FROM transactions WHERE idempotency_key = $1")
        .bind(&key)
        .fetch_optional(&mut *tx)
        .await?;
    if done.is_none() {
        if fund_status != "collecting" && fund_status != "spending" {
            return Err(ApiError::Conflict("quỹ không còn nhận góp"));
        }
        let remaining = due - paid;
        if remaining <= 0 {
            return Err(ApiError::Conflict("đã góp đủ"));
        }
        let tx_id = store::execute_transfer(
            &mut tx,
            NewTransfer {
                session_id: ctx.session.id,
                from: ctx.account,
                to: AccountId(fund_account),
                amount: Amount::new(remaining)?,
                memo: &pay_code,
                kind: "transfer",
                idempotency_key: &key,
                at_sim: ctx.session.now(),
                skip_funds_check: false,
            },
        )
        .await?;
        store::sqlx::query(
            "INSERT INTO payments (id, fund_id, source, amount, memo, payer_user_id, tx_id, obligation_id, match,
                                   created_at_sim)
             SELECT $1, pe.fund_id, 'wallet', $2, $3, $4, $5, $6, 'code', $7
               FROM obligations o JOIN periods pe ON pe.id = o.period_id WHERE o.id = $6",
        )
        .bind(Uuid::new_v4())
        .bind(remaining)
        .bind(&pay_code)
        .bind(ctx.user.0)
        .bind(tx_id)
        .bind(id)
        .bind(ctx.session.now())
        .execute(&mut *tx)
        .await?;
    }

    let (paid_now,): (i64,) = store::sqlx::query_as(&format!("SELECT {PAID_SQL} FROM obligations o WHERE o.id = $1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let balance = store::balance(&mut tx, ctx.account).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "obligation_id": id, "paid": paid_now, "status": obligation::status(due, paid_now, None), "balance": balance,
    })))
}
