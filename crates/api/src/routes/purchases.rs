//! `POST /plan-items/:id/purchase` (BL §7.5, §6.5): chủ quỹ đặt một hạng mục bằng tiền quỹ.
//!
//! Quỹ minh bạch và khoản mua vượt ngưỡng → cả nhóm biểu quyết, thông qua thì mua ngay (`store::settle_vote`).
//! Còn lại → proposal cho chủ quỹ bấm xác nhận. Không bao giờ chi vượt số dư.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::Duration;
use domain::{threshold, AccountId};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

/// Biểu quyết mua: 24h (BL §6.5).
const VOTE_HOURS: i64 = 24;

type ItemRow = (Uuid, Uuid, Uuid, String, i64, String, bool, i32, i64);

pub async fn purchase(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<ItemRow> = store::sqlx::query_as(
        "SELECT f.id, f.owner_id, f.account_id, i.name, i.est_amount, i.status, f.transparent, f.vote_pct, f.vote_abs
           FROM plan_items i JOIN funds f ON f.id = i.fund_id
          WHERE i.id = $1 AND f.session_id = $2 FOR UPDATE OF i",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, owner, account, name, amount, status, transparent, pct, abs) =
        row.ok_or(ApiError::NotFound("không tìm thấy hạng mục"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy hạng mục"));
    }
    if status != "planned" {
        return Err(ApiError::Conflict("hạng mục đã mua hoặc đã hủy"));
    }
    let open: Option<(Uuid,)> = store::sqlx::query_as(
        "SELECT id FROM votes WHERE subject = 'purchase' AND subject_id = $1 AND status = 'open'",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if open.is_some() {
        return Err(ApiError::Conflict("đang biểu quyết mua hạng mục này"));
    }
    let balance = store::balance(&mut tx, AccountId(account)).await?;
    if balance < amount {
        return Err(ApiError::Unprocessable(format!("quỹ mới có {}, chưa đủ tiền mua", store::fmt_vnd(balance))));
    }

    let now = ctx.session.now();
    let same_payee = store::same_payee_24h(&mut tx, fund_id, &name, now).await?;
    let out = if transparent && threshold::needs_vote(amount, balance, i64::from(pct), abs, same_payee) {
        let question = format!(
            "Mua {name} {} bằng tiền quỹ? Khoản này vượt ngưỡng nên cả nhóm biểu quyết.",
            store::fmt_vnd(amount)
        );
        let closes = now + Duration::hours(VOTE_HOURS);
        let vote_id = store::open_vote(
            &mut tx,
            ctx.session.id,
            fund_id,
            "purchase",
            Some(id),
            ctx.user.0,
            &question,
            closes,
            now,
        )
        .await?;
        json!({ "vote_id": vote_id })
    } else {
        let text = format!("Xác nhận mua {name} {} bằng tiền quỹ.", store::fmt_vnd(amount));
        let payload = json!({ "plan_item_id": id });
        let proposal_id =
            store::owner_proposal(&mut tx, ctx.session.id, fund_id, owner, "purchase", payload, &text, now).await?;
        json!({ "proposal_id": proposal_id })
    };
    tx.commit().await?;
    Ok(Json(out))
}
