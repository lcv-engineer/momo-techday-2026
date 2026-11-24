//! Chuyển tiền + Hộ Vệ (kiểm tra trước khi chuyển).

use axum::{extract::State, Json};
use domain::{
    guardian::{self, Draft},
    AccountId, Amount,
};
use serde::{Deserialize, Serialize};
use store::{sqlx::PgConnection, NewTransfer};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

struct Recipient {
    account: AccountId,
    display_name: String,
}

/// Tìm người nhận theo số tài khoản trong sandbox; tên hiển thị ưu tiên tên trong danh bạ.
async fn resolve_recipient(conn: &mut PgConnection, ctx: &Ctx, number: &str) -> ApiResult<Recipient> {
    let row: Option<(Uuid, String)> = store::sqlx::query_as(
        "SELECT a.id, COALESCE(c.alias, a.holder_name)
           FROM accounts a
           LEFT JOIN contacts c ON c.account_id = a.id AND c.owner_user_id = $3
          WHERE a.session_id = $1 AND a.number = $2 AND a.type <> 'system'",
    )
    .bind(ctx.session.id)
    .bind(number.trim())
    .bind(ctx.user.0)
    .fetch_optional(&mut *conn)
    .await?;
    let (id, display_name) = row.ok_or(ApiError::NotFound("không tìm thấy tài khoản nhận"))?;
    if id == ctx.account.0 {
        return Err(ApiError::BadRequest("không thể chuyển cho chính mình".into()));
    }
    Ok(Recipient { account: AccountId(id), display_name })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrecheckReq {
    to_account_number: String,
    amount: Amount,
    #[serde(default)]
    memo: String,
}

#[derive(Serialize)]
pub struct PrecheckResp {
    precheck_id: Uuid,
    recipient_name: String,
    risk: f64,
    alert: bool,
    signals: Vec<guardian::Signal>,
    message: Option<String>,
    /// Số tiền gợi ý khi nghi gõ thừa số 0, để nút "Sửa lại" điền sẵn.
    suggested_amount: Option<i64>,
    fallback_used: bool,
}

/// `POST /transfers/precheck`
pub async fn precheck(State(state): State<AppState>, ctx: Ctx, Json(req): Json<PrecheckReq>) -> ApiResult<Json<PrecheckResp>> {
    let mut conn = state.pool.acquire().await?;
    let recipient = resolve_recipient(&mut conn, &ctx, &req.to_account_number).await?;
    let history = store::outgoing_history(&mut conn, ctx.account, ctx.session.now()).await?;

    let draft = Draft {
        to_account: recipient.account,
        to_account_number: req.to_account_number.trim().to_string(),
        to_name: recipient.display_name.clone(),
        amount: req.amount,
        memo: req.memo.chars().take(200).collect(),
    };
    let features = guardian::compute(&draft, &history);
    let risk = state.weights.score(&features);
    let alert = risk >= state.weights.threshold;

    let (message, fallback_used, latency_ms) = if alert {
        let out = ai::guardian::explain(state.llm.as_ref(), &draft, &features, state.guardian_timeout).await;
        store::log_llm_call(
            &state.pool,
            Some(ctx.session.id),
            "guardian.explain",
            state.llm.model(),
            out.latency_ms,
            out.fallback_used,
            out.error.as_deref(),
        )
        .await;
        (Some(out.value.message), out.fallback_used, Some(out.latency_ms as i32))
    } else {
        (None, false, None)
    };

    let signals = features.signals();
    let precheck_id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO precheck_events (id, user_id, draft, features, score, signals, message, llm_latency_ms)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(precheck_id)
    .bind(ctx.user.0)
    .bind(serde_json::to_value(&draft).unwrap_or_default())
    .bind(serde_json::to_value(&features).unwrap_or_default())
    .bind(risk)
    .bind(signals.iter().map(|s| serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()).collect::<Vec<String>>())
    .bind(&message)
    .bind(latency_ms)
    .execute(&mut *conn)
    .await?;

    Ok(Json(PrecheckResp {
        precheck_id,
        recipient_name: recipient.display_name,
        risk,
        alert,
        signals,
        message,
        suggested_amount: features.extra_zero_of,
        fallback_used,
    }))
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
    precheck_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct TransferResp {
    transaction_id: Uuid,
    balance: i64,
}

/// `POST /transfers`
pub async fn create(State(state): State<AppState>, ctx: Ctx, Json(req): Json<TransferReq>) -> ApiResult<Json<TransferResp>> {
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
            to: recipient.account,
            amount: req.amount,
            memo: &req.memo.chars().take(200).collect::<String>(),
            kind: "transfer",
            refund_of: None,
            idempotency_key: &key,
            precheck_id: req.precheck_id,
            at_sim: ctx.session.now(),
            skip_funds_check: false,
        },
    )
    .await?;
    if let Some(pid) = req.precheck_id {
        store::sqlx::query("UPDATE precheck_events SET decision = 'confirmed' WHERE id = $1 AND user_id = $2 AND decision IS NULL")
            .bind(pid)
            .bind(ctx.user.0)
            .execute(&mut *tx)
            .await?;
    }
    let balance = store::balance(&mut tx, ctx.account).await?;
    tx.commit().await?;
    Ok(Json(TransferResp { transaction_id: id, balance }))
}
