//! Đòi Giúp: vụ hoàn trả và nút "Hoàn tiền 1 chạm" khép kín.

use axum::{
    body::Bytes,
    extract::{Path, State},
    Json,
};
use domain::{
    evidence,
    refund::{self, Channel, OriginalTx, RefundEvent, RefundState},
    AccountId, Amount,
};
use serde::Deserialize;
use serde_json::{json, Value};
use store::{sqlx::PgConnection, NewTransfer};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

type LockedCaseRow = (String, Uuid, Uuid, Uuid, i64, Uuid, Uuid);
type OriginalRow = (Uuid, Uuid, i64, String, String, String, Uuid);
type EventRow = (String, String, chrono::DateTime<chrono::Utc>, String, String, String);

struct CaseRow {
    state: RefundState,
    original_tx_id: Uuid,
    original: OriginalTx,
    requester: Uuid,
    receiver_user: Uuid,
}

/// Đọc vụ việc và khoá dòng `refund_cases` cho tới khi transaction kết thúc.
async fn lock_case(conn: &mut PgConnection, case_id: Uuid, session_id: Uuid) -> ApiResult<CaseRow> {
    let row: Option<LockedCaseRow> = store::sqlx::query_as(
        "SELECT c.state, t.id, t.from_account, t.to_account, t.amount, c.requester_id, ta.user_id
           FROM refund_cases c
           JOIN transactions t ON t.id = c.original_tx_id
           JOIN accounts ta ON ta.id = t.to_account
          WHERE c.id = $1 AND t.session_id = $2
          FOR UPDATE OF c",
    )
    .bind(case_id)
    .bind(session_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (state, tx_id, from, to, amount, requester, receiver_user) =
        row.ok_or(ApiError::NotFound("không tìm thấy vụ việc"))?;
    Ok(CaseRow {
        state: RefundState::parse(&state).ok_or(ApiError::Conflict(format!("trạng thái lạ: {state}")))?,
        original_tx_id: tx_id,
        original: OriginalTx { from_account: AccountId(from), to_account: AccountId(to), amount: Amount::new(amount)? },
        requester,
        receiver_user,
    })
}

fn verify_code(case_id: Uuid) -> String {
    case_id.simple().to_string()[..6].to_uppercase()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateCaseReq {
    original_tx_id: Uuid,
    #[serde(default)]
    reason: String,
}

/// `POST /refund-cases`: người gửi bấm "Tôi chuyển nhầm".
pub async fn create(State(state): State<AppState>, ctx: Ctx, Json(req): Json<CreateCaseReq>) -> ApiResult<Json<Value>> {
    let now = ctx.session.now();
    let mut tx = state.pool.begin().await?;

    let row: Option<OriginalRow> = store::sqlx::query_as(
        "SELECT t.from_account, t.to_account, t.amount, ta.type, u.kind, u.display_name, u.id
           FROM transactions t
           JOIN accounts ta ON ta.id = t.to_account
           JOIN users u ON u.id = ta.user_id
          WHERE t.id = $1 AND t.session_id = $2 AND t.kind = 'transfer'",
    )
    .bind(req.original_tx_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (from, _to, amount, to_type, to_kind, _to_name, receiver_user) =
        row.ok_or(ApiError::NotFound("không tìm thấy giao dịch"))?;
    if from != ctx.account.0 {
        return Err(ApiError::NotFound("không tìm thấy giao dịch"));
    }
    let exists: Option<(Uuid,)> = store::sqlx::query_as("SELECT id FROM refund_cases WHERE original_tx_id = $1")
        .bind(req.original_tx_id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_some() {
        return Err(ApiError::Conflict("giao dịch này đã có yêu cầu hoàn trả".into()));
    }

    // Phòng lạm dụng chiều ngược: cửa hàng → khiếu nại giao dịch, không dùng luồng "nhầm".
    // TODO: thêm điều kiện "đã có lịch sử mua bán", tài khoản mới mở, hạn mức số vụ/tháng.
    let event = if to_kind == "merchant" {
        RefundEvent::LooksLikePurchase
    } else if to_type == "bank_sim" {
        RefundEvent::VerifiedBank
    } else {
        RefundEvent::VerifiedWallet
    };
    let channel = if to_type == "bank_sim" { Channel::Bank } else { Channel::Wallet };
    let next = refund::transition(RefundState::Verifying, event).map_err(|e| ApiError::Conflict(e.to_string()))?;
    let next_action_at = next.next_action_after_hours().map(|h| now + chrono::Duration::hours(h));

    let case_id = Uuid::new_v4();
    let code = verify_code(case_id);
    store::sqlx::query(
        "INSERT INTO refund_cases (id, original_tx_id, requester_id, channel, state, reason, verify_code, next_action_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(case_id)
    .bind(req.original_tx_id)
    .bind(ctx.user.0)
    .bind(match channel {
        Channel::Wallet => "wallet",
        Channel::Bank => "bank",
    })
    .bind(next.as_str())
    .bind(req.reason.chars().take(500).collect::<String>())
    .bind(&code)
    .bind(next_action_at)
    .execute(&mut *tx)
    .await?;

    let amount = Amount::new(amount)?;
    store::append_case_event(&mut tx, case_id, "CREATED", &json!({"original_tx_id": req.original_tx_id, "amount": amount.vnd(), "reason": req.reason}), now).await?;
    store::append_case_event(&mut tx, case_id, next.as_str(), &json!({"event": event}), now).await?;

    if next == RefundState::Requested {
        // TODO(P2): thay câu mẫu bằng route `recovery.draft` (LLM), giữ placeholder số tiền.
        let text = format!(
            "Người gửi cho biết đã chuyển nhầm {amount} cho bạn. Nếu đúng, bạn có thể bấm \"Hoàn tiền\" để tiền về đúng người gửi. \
             Bạn có quyền từ chối kèm lý do. Mã yêu cầu: {code}."
        );
        store::sqlx::query(
            "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, case_id, created_at_sim)
             VALUES ($1,$2,NULL,$3,'system',$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(ctx.session.id)
        .bind(receiver_user)
        .bind(text)
        .bind(case_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(Json(json!({ "case_id": case_id, "state": next, "verify_code": code, "next_action_at": next_action_at })))
}

/// `POST /refund-cases/{id}/accept`: người nhận bấm "Hoàn tiền 1 chạm".
///
/// **Không nhận body.** Đích và số tiền lấy từ giao dịch gốc trong [`refund::accept`].
pub async fn accept(State(state): State<AppState>, ctx: Ctx, Path(case_id): Path<Uuid>, body: Bytes) -> ApiResult<Json<Value>> {
    if !body.is_empty() {
        return Err(ApiError::Unprocessable(
            "yêu cầu hoàn tiền không nhận dữ liệu: tiền luôn về đúng tài khoản gốc, đúng số tiền gốc".into(),
        ));
    }
    let now = ctx.session.now();
    let mut tx = state.pool.begin().await?;
    let case = lock_case(&mut tx, case_id, ctx.session.id).await?;
    let (next, order) = refund::accept(case.state, ctx.account, &case.original)
        .map_err(|e| ApiError::Conflict(e.to_string()))?;

    let key = format!("refund:{case_id}");
    let refund_tx = store::execute_transfer(
        &mut tx,
        NewTransfer {
            session_id: ctx.session.id,
            from: order.from(),
            to: order.to(),
            amount: order.amount(),
            memo: "Hoàn tiền chuyển nhầm",
            kind: "refund",
            refund_of: Some(case.original_tx_id),
            idempotency_key: &key,
            precheck_id: None,
            at_sim: now,
            skip_funds_check: false,
        },
    )
    .await?;

    store::sqlx::query("UPDATE refund_cases SET state = $2, refund_tx_id = $3, next_action_at = NULL WHERE id = $1")
        .bind(case_id)
        .bind(next.as_str())
        .bind(refund_tx)
        .execute(&mut *tx)
        .await?;
    store::append_case_event(&mut tx, case_id, next.as_str(), &json!({"refund_tx_id": refund_tx, "amount": order.amount().vnd()}), now).await?;
    tx.commit().await?;
    Ok(Json(json!({ "case_id": case_id, "state": next, "refund_tx_id": refund_tx })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclineReq {
    reason: String,
}

/// `POST /refund-cases/{id}/decline`: người nhận từ chối kèm lý do. Agent dừng, không tranh luận.
pub async fn decline(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(case_id): Path<Uuid>,
    Json(req): Json<DeclineReq>,
) -> ApiResult<Json<Value>> {
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest("cần nêu lý do từ chối".into()));
    }
    let now = ctx.session.now();
    let mut tx = state.pool.begin().await?;
    let case = lock_case(&mut tx, case_id, ctx.session.id).await?;
    if case.receiver_user != ctx.user.0 {
        return Err(ApiError::Conflict("chỉ người nhận giao dịch gốc mới được từ chối".into()));
    }
    let next = refund::transition(case.state, RefundEvent::ReceiverDeclined).map_err(|e| ApiError::Conflict(e.to_string()))?;
    let next_action_at = next.next_action_after_hours().map(|h| now + chrono::Duration::hours(h));
    store::sqlx::query("UPDATE refund_cases SET state = $2, decline_reason = $3, next_action_at = $4 WHERE id = $1")
        .bind(case_id)
        .bind(next.as_str())
        .bind(reason.chars().take(500).collect::<String>())
        .bind(next_action_at)
        .execute(&mut *tx)
        .await?;
    // TODO(P2): `recovery.classify_reply` cho câu trả lời tự do trong hộp thư.
    store::append_case_event(&mut tx, case_id, next.as_str(), &json!({"reason": reason}), now).await?;
    tx.commit().await?;
    Ok(Json(json!({ "case_id": case_id, "state": next })))
}

/// `GET /refund-cases/{id}`: trạng thái + timeline + kết quả kiểm tra chuỗi hash.
pub async fn get(State(state): State<AppState>, ctx: Ctx, Path(case_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let case = lock_case(&mut tx, case_id, ctx.session.id).await?;
    if ctx.user.0 != case.requester && ctx.user.0 != case.receiver_user {
        return Err(ApiError::NotFound("không tìm thấy vụ việc"));
    }
    let events: Vec<EventRow> = store::sqlx::query_as(
        "SELECT type, payload, at_sim, at_real, prev_hash, hash FROM case_events WHERE case_id = $1 ORDER BY id",
    )
    .bind(case_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let stored: Vec<evidence::StoredEvent<'_>> = events
        .iter()
        .map(|(t, p, _, r, prev, h)| evidence::StoredEvent {
            event_type: t,
            payload_json: p,
            at_real_rfc3339: r,
            prev_hash: prev,
            hash: h,
        })
        .collect();
    let tampered_at = evidence::verify_chain(&stored);

    Ok(Json(json!({
        "case_id": case_id,
        "state": case.state,
        "amount": case.original.amount.vnd(),
        "chain_intact": tampered_at.is_none(),
        "timeline": events.iter().map(|(t, p, at, _, _, h)| json!({
            "type": t, "payload": serde_json::from_str::<Value>(p).unwrap_or(Value::Null), "at": at, "hash": h
        })).collect::<Vec<_>>(),
    })))
}
