//! Bỏ phiếu (BL §6.5). Kết quả do `domain::vote::tally` quyết, qua `store::settle_vote`.

use axum::{
    extract::{Path, State},
    Json,
};
use domain::vote::Choice;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BallotReq {
    choice: Choice,
}

/// `POST /votes/:id/ballot`: bấm lại thì đổi phiếu, khi vote còn mở.
pub async fn ballot(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<BallotReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(Uuid, String, String)> = store::sqlx::query_as(
        "SELECT v.fund_id, v.subject, v.status FROM votes v JOIN funds f ON f.id = v.fund_id
          WHERE v.id = $1 AND f.session_id = $2 FOR UPDATE OF v",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, subject, status) = row.ok_or(ApiError::NotFound("không tìm thấy biểu quyết"))?;
    let member: Option<(i32,)> =
        store::sqlx::query_as("SELECT 1 FROM fund_members WHERE fund_id = $1 AND user_id = $2")
            .bind(fund_id)
            .bind(ctx.user.0)
            .fetch_optional(&mut *tx)
            .await?;
    member.ok_or(ApiError::NotFound("không tìm thấy biểu quyết"))?;
    if status != "open" {
        return Err(ApiError::Conflict("biểu quyết đã đóng"));
    }
    if !store::eligible_voters(&mut tx, fund_id, &subject).await?.contains(&ctx.user.0) {
        return Err(ApiError::Unprocessable("bạn chưa có quyền bầu ở biểu quyết này".into()));
    }
    let choice = match req.choice {
        Choice::Yes => "yes",
        Choice::No => "no",
    };
    store::sqlx::query(
        "INSERT INTO ballots (vote_id, user_id, choice) VALUES ($1,$2,$3)
         ON CONFLICT (vote_id, user_id) DO UPDATE SET choice = EXCLUDED.choice",
    )
    .bind(id)
    .bind(ctx.user.0)
    .bind(choice)
    .execute(&mut *tx)
    .await?;
    let closed = store::settle_vote(&mut tx, id, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "vote_id": id, "choice": choice, "status": closed.unwrap_or("open") })))
}
