//! Quẹt chung từ quỹ và ngân sách sống (BL §7.6, D10; TS §6).
//!
//! - `GET /funds/:id/swipe`: ngân sách sống hôm nay, mã quẹt + hạn mức của mình; chủ quỹ thấy thêm từng thành viên.
//! - `POST /funds/:id/members/:user_id/swipe {enabled, daily_limit?}`: chủ quỹ bật / tắt cho từng người.
//! - `POST /expenses/:id/swipe-approve`: một thành viên khác duyệt khoản quẹt vượt hạn mức.
//! - `GET/POST /shop/:code`: trang điểm bán mở từ QR mã quẹt trên điện thoại thật, không cần đăng nhập.
//!   Giới hạn 30 request/phút mỗi mã như `/pay`. Turnstile bật khi có `TURNSTILE_SECRET`, giống `/pay`.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use store::sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    rate_limit::PAY_LIMIT,
    routes::access::member_role,
    state::AppState,
};

/// `GET /funds/:id/swipe`
pub async fn get(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let role = member_role(&mut conn, &ctx, fund_id).await?;
    let now = ctx.session.now();
    let (transparent, phase): (bool, Option<String>) = store::sqlx::query_as(
        "SELECT f.transparent, t.phase FROM funds f LEFT JOIN trips t ON t.fund_id = f.id WHERE f.id = $1",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let allowance = store::allowance(&mut conn, fund_id, now).await?;
    let (enabled, code, set): (bool, Option<String>, Option<i64>) = store::sqlx::query_as(
        "SELECT spend_enabled, swipe_code, daily_limit FROM fund_members WHERE fund_id = $1 AND user_id = $2",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_one(&mut *conn)
    .await?;
    let limit = allowance.map(|a| set.unwrap_or(a.per_person));
    let used = store::swiped_today(&mut conn, fund_id, ctx.user.0, now).await?;
    let mut out = json!({
        "transparent": transparent, "phase": phase, "allowance": allowance,
        "me": { "enabled": enabled, "code": code, "daily_limit": set, "limit_today": limit, "used_today": used },
    });
    if role == "owner" {
        let rows: Vec<(Uuid, String, bool, Option<i64>)> = store::sqlx::query_as(
            "SELECT m.user_id, u.display_name, m.spend_enabled, m.daily_limit
               FROM fund_members m JOIN users u ON u.id = m.user_id
              WHERE m.fund_id = $1 AND m.left_at IS NULL ORDER BY u.display_name",
        )
        .bind(fund_id)
        .fetch_all(&mut *conn)
        .await?;
        out["members"] = rows
            .into_iter()
            .map(|(id, name, on, l)| json!({ "user_id": id, "name": name, "enabled": on, "daily_limit": l }))
            .collect();
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetReq {
    enabled: bool,
    /// Bỏ trống = bằng ngân sách sống mỗi ngày.
    #[serde(default)]
    daily_limit: Option<i64>,
}

/// `POST /funds/:id/members/:user_id/swipe`: chỉ chủ quỹ; người khác nhận 404.
pub async fn set(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((fund_id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SetReq>,
) -> ApiResult<Json<Value>> {
    if req.daily_limit.is_some_and(|l| !(1..=100_000_000).contains(&l)) {
        return Err(ApiError::BadRequest("daily_limit phải từ 1 đến 100.000.000".into()));
    }
    let mut tx = state.pool.begin().await?;
    if member_role(&mut tx, &ctx, fund_id).await? != "owner" {
        return Err(ApiError::NotFound("không tìm thấy quỹ"));
    }
    let transparent: (bool, bool) = store::sqlx::query_as(
        "SELECT f.transparent, EXISTS (SELECT 1 FROM trips t WHERE t.fund_id = f.id) FROM funds f WHERE f.id = $1",
    )
    .bind(fund_id)
    .fetch_one(&mut *tx)
    .await?;
    if req.enabled && transparent != (true, true) {
        return Err(ApiError::Conflict("quẹt chung chỉ có ở quỹ du lịch bật Quỹ minh bạch"));
    }
    store::set_swipe(&mut tx, fund_id, user_id, req.enabled, req.daily_limit, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "user_id": user_id, "enabled": req.enabled, "daily_limit": req.daily_limit })))
}

/// `POST /expenses/:id/swipe-approve`
pub async fn approve(State(state): State<AppState>, ctx: Ctx, Path(expense_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let fund_id = store::approve_swipe(&mut tx, expense_id, ctx.session.id, ctx.user.0, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "expense_id": expense_id, "fund_id": fund_id, "status": "paid" })))
}

/// Kiểm dạng mã rồi mới đếm tần suất, để chuỗi rác không tốn lượt ghi DynamoDB.
async fn admit(state: &AppState, code: &str) -> ApiResult<String> {
    if code.len() != 20 || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::NotFound("mã quẹt không hợp lệ"));
    }
    let code = code.to_uppercase();
    if !state.limiter.allow(&format!("shop#{code}"), PAY_LIMIT).await {
        return Err(ApiError::TooManyRequests);
    }
    Ok(code)
}

async fn find(conn: &mut PgConnection, code: &str, lock: bool) -> ApiResult<store::Swiper> {
    store::find_swiper(conn, code, lock)
        .await?
        .ok_or(ApiError::NotFound("mã quẹt không hợp lệ, đã tắt hoặc đã hết hạn"))
}

async fn view(conn: &mut PgConnection, s: &store::Swiper) -> ApiResult<Value> {
    let now = store::sim_now(s.clock_offset_s);
    let merchants: Vec<(Uuid, String, String)> =
        store::sqlx::query_as("SELECT id, name, category FROM merchants WHERE destination = $1 ORDER BY name")
            .bind(&s.destination)
            .fetch_all(&mut *conn)
            .await?;
    let limit = store::daily_limit(conn, s.fund_id, s.limit, now).await?;
    let used = store::swiped_today(conn, s.fund_id, s.user_id, now).await?;
    let recent: Vec<(Uuid, String, i64, String)> = store::sqlx::query_as(
        "SELECT id, merchant, amount, status FROM expenses
          WHERE fund_id = $1 AND created_by = $2 AND swipe ORDER BY created_at_sim DESC, id LIMIT 5",
    )
    .bind(s.fund_id)
    .bind(s.user_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(json!({
        "fund_title": s.fund_title, "member": s.name, "simulated": true,
        "active": s.phase == "traveling" && s.transparent,
        "merchants": merchants.into_iter().map(|(id, name, category)| json!({ "id": id, "name": name, "category": category })).collect::<Vec<_>>(),
        "limit_today": limit, "used_today": used, "left_today": (limit - used).max(0),
        "recent": recent.into_iter().map(|(id, merchant, amount, status)| json!({ "expense_id": id, "merchant": merchant, "amount": amount, "status": status })).collect::<Vec<_>>(),
    }))
}

/// `GET /shop/:code`
pub async fn show(State(state): State<AppState>, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    let code = admit(&state, &code).await?;
    let mut conn = state.pool.acquire().await?;
    let s = find(&mut conn, &code, false).await?;
    Ok(Json(view(&mut conn, &s).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwipeBody {
    merchant_id: Uuid,
    amount: i64,
    /// `true` = của riêng tôi; `false` = chung cả nhóm.
    mine: bool,
    idempotency_key: String,
    #[serde(default)]
    turnstile_token: Option<String>,
}

/// `POST /shop/:code`
pub async fn submit(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Json(req): Json<SwipeBody>,
) -> ApiResult<Json<Value>> {
    if req.idempotency_key.len() < 8 || req.idempotency_key.len() > 100 {
        return Err(ApiError::BadRequest("idempotency_key phải dài 8–100 ký tự".into()));
    }
    if !(1_000..=100_000_000).contains(&req.amount) {
        return Err(ApiError::BadRequest("số tiền phải từ 1.000 đến 100.000.000".into()));
    }
    let code = admit(&state, &code).await?;
    state.turnstile.check(req.turnstile_token.as_deref()).await?;
    let mut tx = state.pool.begin().await?;
    let s = find(&mut tx, &code, true).await?;
    let now = store::sim_now(s.clock_offset_s);
    let r =
        store::SwipeReq { merchant_id: req.merchant_id, amount: req.amount, mine: req.mine, key: &req.idempotency_key };
    let result = store::swipe(&mut tx, &s, r, now).await?;
    let mut out = view(&mut tx, &s).await?;
    out["result"] = serde_json::to_value(&result).unwrap_or(Value::Null);
    tx.commit().await?;
    Ok(Json(out))
}
