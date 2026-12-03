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
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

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
    if let Some(why) = store::purchase_blocker(&mut tx, id, ctx.session.now()).await? {
        return Err(ApiError::Conflict(why));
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
        let closes = now + Duration::hours(store::spend_vote_hours(&mut tx, fund_id).await?);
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

#[derive(Deserialize)]
pub struct BatchReq {
    item_ids: Vec<Uuid>,
}

/// Nhiều nhất mỗi lần mua (danh sách "Cần đặt" của một chuyến chỉ vài chục dòng).
const MAX_BATCH: usize = 30;

/// `POST /funds/:id/purchase-batch` (BL §7.5 UC6, quyết định 30/11 và 02/12): chủ quỹ tick nhiều hạng mục
/// trong kế hoạch đã được nhóm thông qua rồi mua một lần bằng tiền quỹ, **không biểu quyết từng món**.
/// Cả lô mua chung một giao dịch DB: thiếu tiền hay một món không mua được thì không món nào bị trừ tiền.
pub async fn purchase_batch(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<BatchReq>,
) -> ApiResult<Json<Value>> {
    let mut ids = req.item_ids;
    ids.sort();
    ids.dedup();
    if ids.is_empty() || ids.len() > MAX_BATCH {
        return Err(ApiError::Unprocessable(format!("chọn từ 1 đến {MAX_BATCH} món")));
    }
    let mut tx = state.pool.begin().await?;
    let fund: Option<(Uuid, Uuid)> =
        store::sqlx::query_as("SELECT owner_id, account_id FROM funds WHERE id = $1 AND session_id = $2")
            .bind(fund_id)
            .bind(ctx.session.id)
            .fetch_optional(&mut *tx)
            .await?;
    let (owner, account) = fund.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::Unprocessable("chỉ chủ quỹ đặt được các món trong kế hoạch".into()));
    }
    // Khóa các dòng theo thứ tự id để hai lần bấm cùng lúc không mua trùng.
    let items: Vec<(Uuid, String, i64, String, bool)> = store::sqlx::query_as(
        "SELECT id, name, est_amount, status, catalog_id IS NOT NULL FROM plan_items
          WHERE fund_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
    )
    .bind(fund_id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    if items.len() != ids.len() {
        return Err(ApiError::NotFound("có món không thuộc kế hoạch của quỹ này"));
    }
    if let Some(i) = items.iter().find(|i| i.3 != "planned") {
        return Err(ApiError::Unprocessable(format!("{} đã mua hoặc đã bỏ khỏi kế hoạch", i.1)));
    }
    if let Some(i) = items.iter().find(|i| !i.4) {
        return Err(ApiError::Unprocessable(format!("{} không đặt được trong ví", i.1)));
    }
    let voting: Option<(String,)> = store::sqlx::query_as(
        "SELECT i.name FROM votes v JOIN plan_items i ON i.id = v.subject_id
          WHERE v.subject = 'purchase' AND v.status = 'open' AND v.subject_id = ANY($1) LIMIT 1",
    )
    .bind(&ids)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((name,)) = voting {
        return Err(ApiError::Unprocessable(format!("{name} đang được biểu quyết mua")));
    }
    let total: i64 = items.iter().map(|i| i.2).sum();
    let balance = store::balance(&mut tx, AccountId(account)).await?;
    if balance < total {
        return Err(ApiError::Unprocessable(format!(
            "quỹ đang có {}, các món đã chọn cần {}",
            store::fmt_vnd(balance),
            store::fmt_vnd(total)
        )));
    }
    let now = ctx.session.now();
    for (id, ..) in &items {
        store::purchase_plan_item(&mut tx, *id, ctx.user.0, now).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "purchased": items.len(), "total": total })))
}
