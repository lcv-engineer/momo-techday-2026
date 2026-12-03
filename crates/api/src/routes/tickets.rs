//! Vé của tôi và giả lập sự cố (quyết định 03/12).
//! - `GET /funds/:id/tickets`: vé điện tử của người đang xem (mỗi món đã mua một vé riêng), kèm khiếu nại nếu có.
//! - `POST /sandbox/incident {plan_item_id, incident}`: Bảng điều khiển demo giả lập sự cố với một món đã mua; agent tự
//!   khiếu nại, nhà cung cấp (giả lập) trả lời sau vài giờ, tiền hoàn về quỹ.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

pub async fn mine(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let member: Option<(i32,)> = store::sqlx::query_as(
        "SELECT 1 FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.user_id = $2 AND f.session_id = $3",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    if member.is_none() {
        return Err(ApiError::NotFound("không tìm thấy quỹ"));
    }
    type Row = (
        Uuid,
        Uuid,
        String,
        String,
        String,
        Option<String>,
        Option<DateTime<Utc>>,
        String,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = store::sqlx::query_as(
        "SELECT t.id, t.plan_item_id, t.kind, t.title, t.booking_code, t.seat, t.valid_on, t.status, c.code, c.status
           FROM tickets t LEFT JOIN complaints c ON c.plan_item_id = t.plan_item_id
          WHERE t.fund_id = $1 AND t.user_id = $2 ORDER BY t.valid_on NULLS LAST, t.title",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_all(&mut *conn)
    .await?;
    let tickets: Vec<Value> = rows
        .into_iter()
        .map(|(id, item, kind, title, code, seat, valid_on, status, complaint, complaint_status)| {
            json!({ "id": id, "plan_item_id": item, "kind": kind, "title": title, "booking_code": code, "seat": seat,
                    "valid_on": valid_on, "status": status,
                    "complaint": complaint.map(|c| json!({ "code": c, "status": complaint_status })) })
        })
        .collect();
    Ok(Json(json!({ "tickets": tickets, "simulated": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncidentReq {
    plan_item_id: Uuid,
    incident: String,
}

/// Bảng điều khiển demo: giả lập sự cố với một món đã mua của quỹ trong sandbox này.
pub async fn incident(State(state): State<AppState>, ctx: Ctx, Json(req): Json<IncidentReq>) -> ApiResult<Json<Value>> {
    if !matches!(req.incident.as_str(), "cancelled" | "delayed" | "closed") {
        return Err(ApiError::BadRequest("incident là cancelled, delayed hoặc closed".into()));
    }
    let mut tx = state.pool.begin().await?;
    let own: Option<(i32,)> = store::sqlx::query_as(
        "SELECT 1 FROM plan_items i JOIN funds f ON f.id = i.fund_id WHERE i.id = $1 AND f.session_id = $2",
    )
    .bind(req.plan_item_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    if own.is_none() {
        return Err(ApiError::NotFound("không tìm thấy món"));
    }
    let code = store::file_complaint(&mut tx, req.plan_item_id, &req.incident, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "code": code, "resolves_in_hours": store::COMPLAINT_HOURS })))
}
