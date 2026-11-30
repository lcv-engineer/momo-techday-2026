//! `POST /funds/:id/leave` (BL §7.3, quyết định 30/11): thành viên xin rút khỏi chuyến.
//!
//! Luồng: tính thử số hoàn (chạy `store::apply_leave` rồi rollback) → thẻ cho người rút bấm xác nhận số tiền
//! → thẻ cho chủ quỹ duyệt → code rút và hoàn tiền ngay (`proposals::confirm`, intent `leave_approve`).

use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::access::member_role,
    state::AppState,
};

pub async fn request(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let now = ctx.session.now();
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    let preview = store::apply_leave(&mut tx, fund_id, ctx.user.0, now).await?;
    tx.rollback().await?;

    let mut tx = state.pool.begin().await?;
    let pending: Option<(Uuid,)> = store::sqlx::query_as(
        "SELECT id FROM proposals WHERE fund_id = $1 AND user_id = $2 AND intent = 'leave' AND status = 'pending'
         UNION ALL
         SELECT id FROM proposals WHERE fund_id = $1 AND intent = 'leave_approve' AND status = 'pending'
                AND payload->>'user_id' = $2::text
         LIMIT 1",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *tx)
    .await?;
    if pending.is_some() {
        return Err(ApiError::Conflict("bạn đã gửi yêu cầu rút, đang chờ xác nhận"));
    }
    let mut text = format!("Bạn rút khỏi chuyến: quỹ hoàn {} về ví của bạn.", store::fmt_vnd(preview.refund));
    if preview.lost > 0 {
        text.push_str(&format!(" Phần vé, phòng đã mua không hoàn được của bạn là {}.", store::fmt_vnd(preview.lost)));
    }
    text.push_str(" Bấm xác nhận để gửi chủ quỹ duyệt.");
    let payload = json!({ "fund_id": fund_id, "refund": preview.refund, "lost": preview.lost });
    let proposal_id =
        store::owner_proposal(&mut tx, ctx.session.id, fund_id, ctx.user.0, "leave", payload, &text, now).await?;
    tx.commit().await?;
    Ok(Json(json!({ "proposal_id": proposal_id, "refund": preview.refund, "lost": preview.lost })))
}

/// Người rút đã xác nhận số tiền → thẻ cho chủ quỹ duyệt. Trả `fund_id`.
pub async fn execute_leave_request(
    conn: &mut store::sqlx::PgConnection,
    ctx: &Ctx,
    payload: &Value,
) -> ApiResult<Uuid> {
    let fund_id = uuid_of(payload, "fund_id")?;
    let refund = payload.get("refund").and_then(Value::as_i64).unwrap_or_default();
    let (owner, name): (Uuid, String) = store::sqlx::query_as(
        "SELECT f.owner_id, u.display_name FROM funds f JOIN users u ON u.id = $2 WHERE f.id = $1",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_one(&mut *conn)
    .await?;
    let text = format!(
        "{name} muốn rút khỏi chuyến. Quỹ sẽ hoàn {} cho bạn ấy theo luật rút. Bấm xác nhận để duyệt.",
        store::fmt_vnd(refund)
    );
    let payload = json!({ "fund_id": fund_id, "user_id": ctx.user.0, "refund": refund });
    store::owner_proposal(conn, ctx.session.id, fund_id, owner, "leave_approve", payload, &text, ctx.session.now())
        .await?;
    Ok(fund_id)
}

/// Chủ quỹ duyệt → rút và hoàn ngay. Số hoàn đổi so với lúc người rút xác nhận (ví dụ vừa mua thêm vé) → 409.
pub async fn execute_leave_approve(
    conn: &mut store::sqlx::PgConnection,
    ctx: &Ctx,
    payload: &Value,
) -> ApiResult<Uuid> {
    let fund_id = uuid_of(payload, "fund_id")?;
    let user = uuid_of(payload, "user_id")?;
    let agreed = payload.get("refund").and_then(Value::as_i64).unwrap_or_default();
    let done = store::apply_leave(conn, fund_id, user, ctx.session.now()).await?;
    if done.refund != agreed {
        return Err(ApiError::Conflict("số hoàn đã thay đổi từ lúc gửi yêu cầu; người rút cần gửi lại yêu cầu"));
    }
    Ok(fund_id)
}

fn uuid_of(payload: &Value, key: &str) -> ApiResult<Uuid> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))
}
