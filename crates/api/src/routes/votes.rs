//! Bỏ phiếu (BL §6.5). Kết quả do `domain::vote::tally` quyết, qua `store::settle_vote`.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::access::member_role,
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BallotReq {
    /// `yes` | `no`; vote chọn phương án thì là key của phương án.
    choice: String,
}

/// `POST /votes/:id/ballot`: bấm lại thì đổi phiếu, khi vote còn mở.
pub async fn ballot(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<BallotReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(Uuid, String, String, Option<Value>)> = store::sqlx::query_as(
        "SELECT v.fund_id, v.subject, v.status, v.options FROM votes v JOIN funds f ON f.id = v.fund_id
          WHERE v.id = $1 AND f.session_id = $2 FOR UPDATE OF v",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, subject, status, options) = row.ok_or(ApiError::NotFound("không tìm thấy biểu quyết"))?;
    member_role(&mut tx, &ctx, fund_id).await?;
    if status != "open" {
        return Err(ApiError::Conflict("biểu quyết đã đóng"));
    }
    if !store::eligible_voters(&mut tx, fund_id, &subject).await?.contains(&ctx.user.0) {
        return Err(ApiError::Unprocessable("bạn chưa có quyền bầu ở biểu quyết này".into()));
    }
    let choice = match &options {
        Some(o) if store::vote_option(o, &req.choice).is_some() => req.choice.as_str(),
        Some(_) => return Err(ApiError::BadRequest("phương án không có trong biểu quyết này".into())),
        None => match req.choice.as_str() {
            "yes" => "yes",
            "no" => "no",
            _ => return Err(ApiError::BadRequest("choice là yes hoặc no".into())),
        },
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

#[derive(Deserialize)]
pub struct CustomOptionReq {
    pct: u32,
}

/// `POST /votes/:id/custom-option` (quyết định 02/12): chủ quỹ thêm một mức dự phòng tự điền (0–30%) làm phương
/// án thứ tư của phiếu dự phòng đang mở. Mỗi phiếu chỉ thêm một lần; mức trùng 5/10/20 thì không cần thêm.
pub async fn custom_option(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<CustomOptionReq>,
) -> ApiResult<Json<Value>> {
    if req.pct > store::BUFFER_MAX_PCT {
        return Err(ApiError::Unprocessable(format!("mức dự phòng từ 0 đến {}%", store::BUFFER_MAX_PCT)));
    }
    let mut tx = state.pool.begin().await?;
    let row: Option<(Uuid, Uuid, String, String, Option<Value>)> = store::sqlx::query_as(
        "SELECT v.fund_id, f.owner_id, v.subject, v.status, v.options FROM votes v JOIN funds f ON f.id = v.fund_id
          WHERE v.id = $1 AND f.session_id = $2 FOR UPDATE OF v",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, owner, subject, status, options) = row.ok_or(ApiError::NotFound("không tìm thấy biểu quyết"))?;
    if subject != "buffer" {
        return Err(ApiError::Unprocessable("chỉ phiếu mức dự phòng mới thêm được mức tự điền".into()));
    }
    if owner != ctx.user.0 {
        return Err(ApiError::Unprocessable("chỉ chủ quỹ thêm được mức tự điền".into()));
    }
    if status != "open" {
        return Err(ApiError::Unprocessable("phiếu đã đóng".into()));
    }
    let mut list = options.and_then(|o| o.as_array().cloned()).unwrap_or_default();
    if list.iter().any(|o| o.get("key").and_then(Value::as_str) == Some("d")) {
        return Err(ApiError::Unprocessable("phiếu này đã có mức tự điền".into()));
    }
    if list.iter().any(|o| o.get("pct").and_then(Value::as_u64) == Some(u64::from(req.pct))) {
        return Err(ApiError::Unprocessable(format!("phiếu đã có mức {}%", req.pct)));
    }
    let (subtotal, people, months) = store::buffer_basis(&mut tx, fund_id).await?;
    list.push(store::buffer_option("d", req.pct, subtotal, people, months));
    list.sort_by_key(|o| o.get("pct").and_then(Value::as_u64).unwrap_or(0));
    let options = Value::Array(list);
    store::sqlx::query("UPDATE votes SET options = $2 WHERE id = $1").bind(id).bind(&options).execute(&mut *tx).await?;
    // Thẻ phiếu trong chat lưu bản phương án lúc mở: cập nhật để mọi người thấy phương án mới.
    store::sqlx::query("UPDATE messages SET card = jsonb_set(card, '{options}', $2) WHERE card->>'vote_id' = $1::text")
        .bind(id)
        .bind(&options)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "vote_id": id, "options": options })))
}
