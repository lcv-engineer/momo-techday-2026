//! Chuyển tiền giữa các ví trong sandbox.

use axum::{extract::State, Json};
use domain::{AccountId, Amount};
use serde::{Deserialize, Serialize};
use store::{sqlx::PgConnection, NewTransfer};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

/// Tìm tài khoản nhận theo số tài khoản trong sandbox.
async fn resolve_recipient(conn: &mut PgConnection, ctx: &Ctx, number: &str) -> ApiResult<AccountId> {
    let row: Option<(Uuid,)> =
        store::sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND number = $2 AND type <> 'system'")
            .bind(ctx.session.id)
            .bind(number.trim())
            .fetch_optional(&mut *conn)
            .await?;
    let (id,) = row.ok_or(ApiError::NotFound("không tìm thấy tài khoản nhận"))?;
    if id == ctx.account.0 {
        return Err(ApiError::BadRequest("không thể chuyển cho chính mình".into()));
    }
    Ok(AccountId(id))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferReq {
    to_account_number: String,
    amount: Amount,
    #[serde(default)]
    memo: String,
    /// Client sinh một lần cho mỗi lần bấm "Chuyển"; gửi lại không bị trừ tiền hai lần.
    idempotency_key: String,
}

#[derive(Serialize)]
pub struct TransferResp {
    transaction_id: Uuid,
    balance: i64,
}

/// `POST /transfers`
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Json(req): Json<TransferReq>,
) -> ApiResult<Json<TransferResp>> {
    if req.idempotency_key.len() < 8 || req.idempotency_key.len() > 100 {
        return Err(ApiError::BadRequest("idempotency_key phải dài 8–100 ký tự".into()));
    }
    let mut tx = state.pool.begin().await?;
    let recipient = resolve_recipient(&mut tx, &ctx, &req.to_account_number).await?;
    let key = format!("{}:{}", ctx.session.id, req.idempotency_key);
    let id = store::execute_transfer(
        &mut tx,
        NewTransfer {
            session_id: ctx.session.id,
            from: ctx.account,
            to: recipient,
            amount: req.amount,
            memo: &req.memo.chars().take(200).collect::<String>(),
            kind: "transfer",
            idempotency_key: &key,
            at_sim: ctx.session.now(),
            skip_funds_check: false,
        },
    )
    .await?;
    let balance = store::balance(&mut tx, ctx.account).await?;
    tx.commit().await?;
    Ok(Json(TransferResp { transaction_id: id, balance }))
}
