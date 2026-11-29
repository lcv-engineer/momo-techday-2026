//! `POST /agent/message` (TS §5): lưu câu → Router → Guard → code dựng proposal hoặc kế hoạch.
//!
//! Lưu câu người dùng thất bại thì trả lỗi thật và không gọi LLM. LLM lỗi thì trả form thủ công.
//! shortcut: chưa nhớ "ý định đang chờ" giữa các lượt (ai-agents §15.1 mục 3); thiếu thông tin thì hỏi lại
//! trong câu trả lời, người dùng gõ lại cả câu. Thêm bảng ý định chờ khi làm hội thoại nhiều lượt.

use ai::router::{Intent, Occasion as RouterOccasion, Route, SplitMode};
use axum::{extract::State, Json};
use domain::{guard, Amount};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::{
        proposals::{create_fund_proposal, CreateFundForm, Occasion},
        trips::{kickoff, KickoffForm},
    },
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageReq {
    #[serde(default)]
    fund_id: Option<Uuid>,
    text: String,
}

fn label(field: &str) -> &'static str {
    match field {
        "destination" => "điểm đến",
        "days" => "số ngày",
        "budget_per_person" => "budget mỗi người",
        "depart_in_months" => "khi nào đi",
        "title" => "tên quỹ",
        "amount_per_member" => "số tiền mỗi người",
        "deadline_days" => "hạn góp",
        _ => "thông tin khác",
    }
}

fn ask(missing: &[&str]) -> Value {
    let list: Vec<&str> = missing.iter().map(|m| label(m)).collect();
    json!({ "type": "ask", "text": format!("Mình cần thêm: {}.", list.join(", ")), "missing": missing })
}

/// Guard: số tiền Router trả về phải có trong câu người dùng (ai-agents §15.1 mục 4). Không có thì bỏ.
fn guarded(amount: Option<i64>, said: &[i64]) -> Option<i64> {
    amount.filter(|a| said.contains(a))
}

/// `POST /agent/message`
pub async fn message(State(state): State<AppState>, ctx: Ctx, Json(req): Json<MessageReq>) -> ApiResult<Json<Value>> {
    let text = req.text.trim().to_string();
    if text.is_empty() || text.chars().count() > 1000 {
        return Err(ApiError::BadRequest("tin nhắn phải dài 1–1000 ký tự".into()));
    }
    let mut conn = state.pool.acquire().await?;
    if let Some(fund_id) = req.fund_id {
        let member: Option<(i32,)> = store::sqlx::query_as(
            "SELECT 1 FROM fund_members m JOIN funds f ON f.id = m.fund_id
              WHERE m.fund_id = $1 AND m.user_id = $2 AND f.session_id = $3",
        )
        .bind(fund_id)
        .bind(ctx.user.0)
        .bind(ctx.session.id)
        .fetch_optional(&mut *conn)
        .await?;
        member.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    }
    // Lưu câu trước khi gọi LLM; lỗi lưu thì dừng ở đây (TS §5).
    let now = ctx.session.now();
    store::sqlx::query(
        "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, fund_id, created_at_sim)
         VALUES ($1,$2,$3,NULL,'agent',$4,$5,$6)",
    )
    .bind(Uuid::new_v4())
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(&text)
    .bind(req.fund_id)
    .bind(now)
    .execute(&mut *conn)
    .await?;

    let names: Vec<(String,)> = store::sqlx::query_as(
        "SELECT display_name FROM users WHERE session_id = $1 AND kind = 'personal' ORDER BY display_name",
    )
    .bind(ctx.session.id)
    .fetch_all(&mut *conn)
    .await?;
    let names: Vec<String> = names.into_iter().map(|n| n.0).collect();
    drop(conn);
    let today = store::vn_time(now).format("%Y-%m-%d").to_string();
    let out = ai::router::route(state.llm.as_ref(), &text, &today, &names).await;
    store::log_llm_call(
        &state.pool,
        Some(ctx.session.id),
        ai::router::ROUTE,
        state.llm.model(),
        out.latency_ms,
        out.fallback_used,
        out.error.as_deref(),
    )
    .await;
    if out.fallback_used {
        return Ok(Json(json!({
            "intent": "other", "fallback": true,
            "reply": { "type": "form", "text": "Mình chưa xử lý được câu này. Bạn điền form bên dưới nhé.",
                       "forms": ["kickoff_trip", "create_fund"] },
        })));
    }
    let said = guard::amounts_in(&text);
    let r: Route = out.value;
    let reply = match r.intent {
        Intent::KickoffTrip => {
            let budget = guarded(r.budget_per_person, &said);
            let mut missing = vec![];
            if r.destination.as_deref().map(str::trim).unwrap_or("").is_empty() {
                missing.push("destination");
            }
            if r.days.is_none() {
                missing.push("days");
            }
            if budget.is_none() {
                missing.push("budget_per_person");
            }
            if r.depart_in_months.is_none() {
                missing.push("depart_in_months");
            }
            if !missing.is_empty() {
                ask(&missing)
            } else {
                let form = KickoffForm {
                    destination: r.destination.clone().unwrap_or_default(),
                    origin: r.origin.clone(),
                    days: r.days.unwrap_or_default(),
                    budget_per_person: Amount::new(budget.unwrap_or_default())?,
                    depart_in_months: r.depart_in_months.unwrap_or_default(),
                    split_mode: r.split_mode.map(|m| match m {
                        SplitMode::Equal => "equal".to_string(),
                        SplitMode::Items => "items".to_string(),
                    }),
                };
                kickoff(&state, &ctx, form).await?
            }
        }
        Intent::CreateFund => {
            let amount = guarded(r.amount_per_member, &said);
            let mut missing = vec![];
            if r.title.as_deref().map(str::trim).unwrap_or("").is_empty() {
                missing.push("title");
            }
            if amount.is_none() {
                missing.push("amount_per_member");
            }
            if r.deadline_days.is_none() {
                missing.push("deadline_days");
            }
            if !missing.is_empty() {
                ask(&missing)
            } else {
                let form = CreateFundForm {
                    title: r.title.clone().unwrap_or_default(),
                    occasion: match r.occasion {
                        Some(RouterOccasion::Sensitive) => Occasion::Sensitive,
                        Some(RouterOccasion::Neutral) => Occasion::Neutral,
                        _ => Occasion::Happy,
                    },
                    amount_per_member: Amount::new(amount.unwrap_or_default())?,
                    deadline_days: r.deadline_days.unwrap_or_default(),
                    member_ids: vec![],
                    honoree_id: None,
                };
                let mut conn = state.pool.acquire().await?;
                create_fund_proposal(&mut conn, &ctx, form).await?
            }
        }
        _ => json!({ "type": "text", "text": "Việc này mình chưa làm được trong bản demo." }),
    };
    Ok(Json(json!({ "intent": r.intent, "fallback": false, "reply": reply })))
}
