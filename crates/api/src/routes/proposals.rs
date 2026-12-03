//! Proposal: mọi việc làm đổi tiền đi qua đây (tech spec §5). Người tạo bấm xác nhận thì code mới thực thi.
//!
//! `POST /proposals` là form thủ công (route tạm, cũng là câu mẫu dự phòng khi LLM lỗi).
//! Agent `intent.route` sau này tạo đúng loại proposal này.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use domain::Amount;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use store::sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::access::{insert_fund, NewFund},
    state::AppState,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Occasion {
    Happy,
    Neutral,
    Sensitive,
}

impl Occasion {
    fn as_str(self) -> &'static str {
        match self {
            Occasion::Happy => "happy",
            Occasion::Neutral => "neutral",
            Occasion::Sensitive => "sensitive",
        }
    }
}

/// Form tạo quỹ một lần. `member_ids` rỗng = cả nhóm trong sandbox.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFundForm {
    pub title: String,
    pub occasion: Occasion,
    pub amount_per_member: Amount,
    pub deadline_days: i64,
    #[serde(default)]
    pub member_ids: Vec<Uuid>,
    #[serde(default)]
    pub honoree_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProposalReq {
    intent: String,
    payload: CreateFundForm,
}

/// Payload đã chuẩn hóa, lưu trong `proposals.payload`. Mọi con số do code tính.
#[derive(Serialize, Deserialize)]
struct CreateFund {
    title: String,
    occasion: Occasion,
    amount_per_member: i64,
    payer_ids: Vec<Uuid>,
    honoree_id: Option<Uuid>,
    total: i64,
    deadline_sim: DateTime<Utc>,
}

/// Thành viên nhóm của phiên (quyết định 02/12: chủ quỹ thêm từng người; người chưa được thêm không tính).
pub async fn session_people(conn: &mut PgConnection, session_id: Uuid) -> ApiResult<Vec<Uuid>> {
    let rows: Vec<(Uuid,)> = store::sqlx::query_as(
        "SELECT u.id FROM users u JOIN group_members g ON g.session_id = u.session_id AND g.user_id = u.id
          WHERE u.session_id = $1 ORDER BY u.display_name",
    )
    .bind(session_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// `POST /proposals`
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Json(req): Json<CreateProposalReq>,
) -> ApiResult<Json<Value>> {
    if req.intent != "create_fund" {
        return Err(ApiError::BadRequest("intent chỉ hỗ trợ create_fund".into()));
    }
    let mut conn = state.pool.acquire().await?;
    Ok(Json(create_fund_proposal(&mut conn, &ctx, req.payload).await?))
}

/// Dựng proposal tạo quỹ một lần, dùng cho form thủ công và cho agent (`create_fund`).
pub async fn create_fund_proposal(conn: &mut PgConnection, ctx: &Ctx, f: CreateFundForm) -> ApiResult<Value> {
    let title = f.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(ApiError::BadRequest("tên quỹ phải dài 1–200 ký tự".into()));
    }
    if !(1..=90).contains(&f.deadline_days) {
        return Err(ApiError::BadRequest("deadline_days phải trong khoảng 1..90".into()));
    }

    let people = session_people(conn, ctx.session.id).await?;
    let mut members = if f.member_ids.is_empty() { people.clone() } else { f.member_ids.clone() };
    members.sort();
    members.dedup();
    if members.iter().any(|m| !people.contains(m)) {
        return Err(ApiError::BadRequest("có thành viên không thuộc nhóm".into()));
    }
    if let Some(h) = f.honoree_id {
        if !people.contains(&h) {
            return Err(ApiError::BadRequest("người được tặng không thuộc nhóm".into()));
        }
        if h == ctx.user.0 {
            return Err(ApiError::BadRequest("người được tặng không thể là chủ quỹ".into()));
        }
    }
    // Người được tặng không góp (BL §6.7).
    let payer_ids: Vec<Uuid> = members.into_iter().filter(|m| Some(*m) != f.honoree_id).collect();
    if payer_ids.is_empty() {
        return Err(ApiError::BadRequest("quỹ cần ít nhất một người góp".into()));
    }

    let amount = f.amount_per_member.vnd();
    let total = amount * payer_ids.len() as i64;
    let payload = CreateFund {
        title,
        occasion: f.occasion,
        amount_per_member: amount,
        payer_ids,
        honoree_id: f.honoree_id,
        total,
        deadline_sim: ctx.session.now() + Duration::days(f.deadline_days),
    };

    let id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO proposals (id, session_id, user_id, intent, payload) VALUES ($1,$2,$3,'create_fund',$4)",
    )
    .bind(id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(serde_json::to_value(&payload).expect("payload serializes"))
    .execute(&mut *conn)
    .await?;

    Ok(json!({
        "proposal_id": id,
        "intent": "create_fund",
        "card": {
            "title": payload.title,
            "occasion": payload.occasion,
            "amount_per_member": amount,
            "payers": payload.payer_ids.len(),
            "total": total,
            "deadline_sim": payload.deadline_sim,
        }
    }))
}

/// Khóa proposal của chính người gọi; chỉ đi tiếp khi còn `pending` (bấm lần hai → 409).
async fn lock_pending(conn: &mut PgConnection, ctx: &Ctx, id: Uuid) -> ApiResult<(String, Value)> {
    let row: Option<(Uuid, String, Value, String)> = store::sqlx::query_as(
        "SELECT user_id, intent, payload, status FROM proposals WHERE id = $1 AND session_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    let (owner, intent, payload, status) = row.ok_or(ApiError::NotFound("không tìm thấy yêu cầu"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy yêu cầu"));
    }
    if status != "pending" {
        return Err(ApiError::Conflict("việc này đã được xử lý rồi (đã xác nhận hoặc đã hủy)"));
    }
    Ok((intent, payload))
}

fn new_pay_code() -> String {
    store::new_pay_code()
}

async fn execute_create_fund(conn: &mut PgConnection, ctx: &Ctx, p: CreateFund) -> ApiResult<Uuid> {
    let now = ctx.session.now();
    let fund_id = insert_fund(
        conn,
        ctx,
        NewFund {
            kind: "one_off",
            title: &p.title,
            occasion: p.occasion.as_str(),
            split_mode: "equal",
            transparent: false,
            status: "collecting",
            deadline_sim: p.deadline_sim,
            honoree_id: p.honoree_id,
            members: &p.payer_ids,
        },
    )
    .await?;

    let period_id = Uuid::new_v4();
    store::sqlx::query("INSERT INTO periods (id, fund_id, no, due_at_sim) VALUES ($1,$2,1,$3)")
        .bind(period_id)
        .bind(fund_id)
        .bind(p.deadline_sim)
        .execute(&mut *conn)
        .await?;
    let sensitive = matches!(p.occasion, Occasion::Sensitive);
    let remind_at = store::one_off_remind_times(p.deadline_sim, now, sensitive);
    for m in &p.payer_ids {
        let ob_id = Uuid::new_v4();
        store::sqlx::query(
            "INSERT INTO obligations (id, period_id, user_id, amount_due, due_at_sim, pay_code)
             VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(ob_id)
        .bind(period_id)
        .bind(m)
        .bind(p.amount_per_member)
        .bind(p.deadline_sim)
        .bind(new_pay_code())
        .execute(&mut *conn)
        .await?;
        for (i, at) in remind_at.iter().enumerate() {
            let payload = json!({ "obligation_id": ob_id, "n": i + 1 });
            store::schedule_job(conn, ctx.session.id, Some(fund_id), "remind", *at, payload).await?;
        }
    }

    // Tin mời chung khi mở quỹ (BL §6.4). Dịp tang: nháp, chủ quỹ duyệt rồi mới gửi.
    let text = format!(
        "Quỹ \u{201c}{}\u{201d} đã mở: mỗi người góp {}, hạn {}.",
        p.title,
        store::fmt_vnd(p.amount_per_member),
        store::vn_time(p.deadline_sim).format("%d/%m")
    );
    store::post_message(
        conn,
        store::NewMessage {
            session_id: ctx.session.id,
            fund_id,
            to_user: None,
            text: &text,
            card: Some(json!({ "type": "fund_open", "fund_id": fund_id })),
            draft: sensitive,
            at_sim: now,
        },
    )
    .await?;
    Ok(fund_id)
}

/// `POST /proposals/:id/confirm`: thực thi trong một transaction, chỉ một lần.
pub async fn confirm(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let (intent, payload) = lock_pending(&mut tx, &ctx, id).await?;
    let fund_id = match intent.as_str() {
        "create_fund" => {
            let p: CreateFund = serde_json::from_value(payload)
                .map_err(|e| ApiError::Unprocessable(format!("payload proposal hỏng: {e}")))?;
            execute_create_fund(&mut tx, &ctx, p).await?
        }
        "create_trip_fund" => crate::routes::trips::execute_create_trip_fund(&mut tx, &ctx, &payload).await?,
        "purchase" => {
            let item: Uuid = payload
                .get("plan_item_id")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok())
                .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
            store::purchase_plan_item(&mut tx, item, ctx.user.0, ctx.session.now()).await?;
            store::sqlx::query_as::<_, (Uuid,)>("SELECT fund_id FROM plan_items WHERE id = $1")
                .bind(item)
                .fetch_one(&mut *tx)
                .await?
                .0
        }
        "pay_expense" => {
            let expense: Uuid = payload
                .get("expense_id")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok())
                .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
            // Chống chia nhỏ (BL §6.5) cần tên quán; bill đến từ biểu quyết (status voting) đã qua bước đó.
            let (no_merchant,): (bool,) = store::sqlx::query_as(
                "SELECT e.status = 'draft' AND f.transparent AND e.merchant = ''
                   FROM expenses e JOIN funds f ON f.id = e.fund_id WHERE e.id = $1",
            )
            .bind(expense)
            .fetch_one(&mut *tx)
            .await?;
            if no_merchant {
                return Err(ApiError::Unprocessable(
                    "bill chưa có tên quán: đợi đọc bill xong, hoặc bấm Sửa món để nhập, rồi mới chi được".into(),
                ));
            }
            store::pay_expense(&mut tx, expense, ctx.session.now()).await?
        }
        "leave" => crate::routes::leave::execute_leave_request(&mut tx, &ctx, &payload).await?,
        "leave_approve" => crate::routes::leave::execute_leave_approve(&mut tx, &ctx, &payload).await?,
        "rebalance" => execute_rebalance(&mut tx, &ctx, id, &payload).await?,
        "edit_plan" => crate::routes::plan_edit::execute(&mut tx, &ctx, &payload).await?,
        // Mua tất cả vé (03/12): mọi món đặt được còn lại, một giao dịch; thiếu tiền thì không món nào bị trừ.
        "buy_all" => {
            let fund_id: Uuid = payload
                .get("fund_id")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok())
                .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
            let items: Vec<(Uuid,)> = store::sqlx::query_as(&format!(
                "SELECT id FROM plan_items WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NOT NULL
                  ORDER BY {} FOR UPDATE",
                store::PURCHASE_ORDER_SQL
            ))
            .bind(fund_id)
            .fetch_all(&mut *tx)
            .await?;
            // Đã mua hết trước đó (vd tự mua lúc chốt): xác nhận vẫn thành công, không còn gì để mua.
            let now = ctx.session.now();
            for (id,) in &items {
                if store::purchase_blocker(&mut tx, *id, now).await?.is_none() {
                    store::purchase_plan_item(&mut tx, *id, ctx.user.0, now).await?;
                }
            }
            fund_id
        }
        "plan_change" => {
            let change: Uuid = payload
                .get("change_id")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok())
                .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
            let (fund_id,): (Uuid,) = store::sqlx::query_as("SELECT fund_id FROM plan_changes WHERE id = $1")
                .bind(change)
                .fetch_one(&mut *tx)
                .await?;
            store::apply_plan_change(&mut tx, ctx.session.id, fund_id, change, ctx.session.now()).await?;
            fund_id
        }
        "bill_exception" => crate::routes::expenses::execute_exception(&mut tx, &ctx, &payload).await?,
        _ => return Err(ApiError::Unprocessable(format!("intent chưa hỗ trợ: {intent}"))),
    };
    store::sqlx::query("UPDATE proposals SET status = 'confirmed', fund_id = $2 WHERE id = $1")
        .bind(id)
        .bind(fund_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "proposal_id": id, "status": "confirmed", "fund_id": fund_id })))
}

/// Vote cách bù tiền hòa phiếu, chủ quỹ xác nhận một phương án: áp phương án đó, hủy thẻ của các phương án kia.
async fn execute_rebalance(conn: &mut PgConnection, ctx: &Ctx, proposal: Uuid, payload: &Value) -> ApiResult<Uuid> {
    let vote_id: Uuid = payload
        .get("vote_id")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
    let key = payload.get("option").and_then(Value::as_str).unwrap_or_default().to_string();
    let row: Option<(Uuid, String, Option<Value>, String)> = store::sqlx::query_as(
        "SELECT v.fund_id, v.status, v.options, v.subject FROM votes v JOIN funds f ON f.id = v.fund_id
          WHERE v.id = $1 AND f.session_id = $2 FOR UPDATE OF v",
    )
    .bind(vote_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    let (fund_id, status, options, subject) = row.ok_or(ApiError::NotFound("không tìm thấy biểu quyết"))?;
    let option = options
        .as_ref()
        .and_then(|o| store::vote_option(o, &key))
        .cloned()
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
    if status != "owner_decides" {
        return Err(ApiError::Conflict("biểu quyết này không chờ chủ quỹ quyết"));
    }
    store::sqlx::query("UPDATE votes SET status = 'passed', result = $2 WHERE id = $1")
        .bind(vote_id)
        .bind(&key)
        .execute(&mut *conn)
        .await?;
    store::sqlx::query(
        "UPDATE proposals SET status = 'cancelled'
          WHERE intent = 'rebalance' AND status = 'pending' AND payload->>'vote_id' = $1::text AND id <> $2",
    )
    .bind(vote_id)
    .bind(proposal)
    .execute(&mut *conn)
    .await?;
    // Dùng chung cho mọi vote chọn phương án hòa phiếu: cách bù tiền, mức dự phòng (02/12).
    store::apply_option(conn, &subject, ctx.session.id, fund_id, &option, ctx.session.now()).await?;
    Ok(fund_id)
}

/// `POST /proposals/:id/cancel`
pub async fn cancel(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    lock_pending(&mut tx, &ctx, id).await?;
    store::sqlx::query("UPDATE proposals SET status = 'cancelled' WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "proposal_id": id, "status": "cancelled" })))
}
