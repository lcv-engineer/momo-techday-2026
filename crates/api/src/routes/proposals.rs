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

/// Người dùng thường trong sandbox (không tính tài khoản hệ thống).
pub async fn session_people(conn: &mut PgConnection, session_id: Uuid) -> ApiResult<Vec<Uuid>> {
    let rows: Vec<(Uuid,)> =
        store::sqlx::query_as("SELECT id FROM users WHERE session_id = $1 AND kind = 'personal' ORDER BY display_name")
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
    let (owner, intent, payload, status) = row.ok_or(ApiError::NotFound("không tìm thấy proposal"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy proposal"));
    }
    if status != "pending" {
        return Err(ApiError::Conflict("proposal đã được xử lý"));
    }
    Ok((intent, payload))
}

fn new_pay_code() -> String {
    store::new_pay_code()
}

async fn execute_create_fund(conn: &mut PgConnection, ctx: &Ctx, p: CreateFund) -> ApiResult<Uuid> {
    let now = ctx.session.now();
    let fund_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO accounts (id, user_id, session_id, type, number, holder_name) VALUES ($1,$2,$3,'fund',$4,$5)",
    )
    .bind(account_id)
    .bind(ctx.user.0)
    .bind(ctx.session.id)
    .bind(format!("QUY-{}", fund_id.simple().to_string()[..8].to_uppercase()))
    .bind(&p.title)
    .execute(&mut *conn)
    .await?;
    store::sqlx::query(
        "INSERT INTO funds (id, session_id, owner_id, account_id, kind, title, occasion, deadline_sim, honoree_id,
                            status, created_at_sim)
         VALUES ($1,$2,$3,$4,'one_off',$5,$6,$7,$8,'collecting',$9)",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(account_id)
    .bind(&p.title)
    .bind(p.occasion.as_str())
    .bind(p.deadline_sim)
    .bind(p.honoree_id)
    .bind(now)
    .execute(&mut *conn)
    .await?;

    store::sqlx::query("INSERT INTO fund_members (fund_id, user_id, role) VALUES ($1,$2,'owner')")
        .bind(fund_id)
        .bind(ctx.user.0)
        .execute(&mut *conn)
        .await?;
    for m in p.payer_ids.iter().filter(|m| **m != ctx.user.0) {
        store::sqlx::query("INSERT INTO fund_members (fund_id, user_id, role) VALUES ($1,$2,'member')")
            .bind(fund_id)
            .bind(m)
            .execute(&mut *conn)
            .await?;
    }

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

/// `POST /proposals/:id/cancel`
pub async fn cancel(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    lock_pending(&mut tx, &ctx, id).await?;
    store::sqlx::query("UPDATE proposals SET status = 'cancelled' WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "proposal_id": id, "status": "cancelled" })))
}
