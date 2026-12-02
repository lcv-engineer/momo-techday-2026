//! `POST /agent/message` (TS §5): lưu câu → Router → Guard → code dựng proposal hoặc kế hoạch.
//!
//! Lưu câu người dùng thất bại thì trả lỗi thật và không gọi LLM. LLM lỗi thì trả form thủ công.
//! shortcut: chưa nhớ "ý định đang chờ" giữa các lượt (ai-agents §15.1 mục 3); thiếu thông tin thì hỏi lại
//! trong câu trả lời, người dùng gõ lại cả câu. Thêm bảng ý định chờ khi làm hội thoại nhiều lượt.

use ai::router::{BudgetScope, Intent, Occasion as RouterOccasion, Route, SplitMode};
use axum::{
    extract::{Path, State},
    Json,
};
use domain::{guard, Amount};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::{
        access::member_role,
        expenses, funds, plan_edit,
        proposals::{create_fund_proposal, CreateFundForm, Occasion},
        trips,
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

/// Câu trả lời cho `need_time` / `query_status` từ bảng quỹ của người hỏi. Không nêu tên ai chưa đóng.
fn status_reply(intent: Intent, f: &Value) -> Value {
    let mine = &f["mine"];
    let owing = mine["status"].as_str().is_some_and(|s| s == "unpaid" || s == "partial");
    let (due, paid) = (mine["amount_due"].as_i64().unwrap_or(0), mine["paid"].as_i64().unwrap_or(0));
    if intent == Intent::NeedTime {
        return match mine["obligation_id"].as_str() {
            Some(_) if !mine["arrangement"].is_null() => {
                json!({ "type": "text", "text": "Bạn đã chọn chia đợt hoặc lùi hạn rồi, mình nhắc theo lịch mới nhé." })
            }
            Some(ob) if owing => json!({
                "type": "need_time", "obligation_id": ob,
                "text": format!("Không sao, phần còn lại của bạn là {}. Bạn chọn cách nào cũng được, nhóm chỉ thấy bạn đang hoàn thành phần góp.",
                                store::fmt_vnd(due - paid)),
            }),
            Some(_) => json!({ "type": "text", "text": "Bạn đã góp đủ kỳ này rồi, không cần thêm thời gian đâu." }),
            None => json!({ "type": "text", "text": "Quỹ này chưa có khoản góp nào của bạn." }),
        };
    }
    let mut text = format!(
        "Quỹ “{}”: đã góp {}/{}, số dư {}.",
        f["title"].as_str().unwrap_or(""),
        store::fmt_vnd(f["collected"].as_i64().unwrap_or(0)),
        store::fmt_vnd(f["target"].as_i64().unwrap_or(0)),
        store::fmt_vnd(f["balance"].as_i64().unwrap_or(0)),
    );
    if mine["obligation_id"].is_string() {
        text += &format!(" Phần của bạn: đã góp {}/{}.", store::fmt_vnd(paid), store::fmt_vnd(due));
    }
    if let Some(n) = f["unpaid"].as_array().map(Vec::len).filter(|n| *n > 0) {
        text += &format!(" Còn {n} khoản chưa đóng, bạn xem ở tab Quỹ.");
    }
    json!({ "type": "text", "text": text })
}

/// `POST /agent/message`
pub async fn message(State(state): State<AppState>, ctx: Ctx, Json(req): Json<MessageReq>) -> ApiResult<Json<Value>> {
    let text = req.text.trim().to_string();
    if text.is_empty() || text.chars().count() > 1000 {
        return Err(ApiError::BadRequest("tin nhắn phải dài 1–1000 ký tự".into()));
    }
    let mut conn = state.pool.acquire().await?;
    if let Some(fund_id) = req.fund_id {
        member_role(&mut conn, &ctx, fund_id).await?;
    }
    // Lưu câu trước khi gọi LLM; lỗi lưu thì dừng ở đây (TS §5). Lưu riêng cho người gửi: chưa biết ý định thì
    // nhóm chưa đọc được (xin thêm thời gian là chuyện riêng, TS §11). Router xong mới mở cho nhóm.
    let now = ctx.session.now();
    let msg_id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, fund_id, created_at_sim)
         VALUES ($1,$2,$3,$3,'agent',$4,$5,$6)",
    )
    .bind(msg_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(&text)
    .bind(req.fund_id)
    .bind(now)
    .execute(&mut *conn)
    .await?;

    let group: Vec<(Uuid, String)> = store::sqlx::query_as(
        "SELECT id, display_name FROM users WHERE session_id = $1 AND kind = 'personal' ORDER BY display_name",
    )
    .bind(ctx.session.id)
    .fetch_all(&mut *conn)
    .await?;
    let names: Vec<String> = group.iter().map(|n| n.1.clone()).collect();
    drop(conn);
    let today = store::vn_time(now).format("%Y-%m-%d").to_string();
    let llm = state.llm_for(ctx.session.id).await;
    let out = ai::router::route(llm.as_ref(), &text, &today, &names).await;
    state.log_llm(ctx.session.id, ai::router::ROUTE, llm.as_ref(), &out).await;
    if out.fallback_used {
        return Ok(Json(json!({
            "intent": "other", "fallback": true,
            "reply": { "type": "form", "text": "Mình chưa xử lý được câu này. Bạn điền form bên dưới nhé.",
                       "forms": ["kickoff_trip", "create_fund"] },
        })));
    }
    let r: Route = out.value;
    // Xin thêm thời gian: không lưu lý do (TS §11), chỉ giữ câu trung tính và vẫn riêng. Hỏi tình hình: giữ riêng.
    // Ý định khác: mở cho nhóm như tin chat thường.
    let visibility = match r.intent {
        Intent::NeedTime => Some("UPDATE messages SET text = 'Tôi cần thêm thời gian.' WHERE id = $1"),
        Intent::QueryStatus => None,
        _ => Some("UPDATE messages SET to_user = NULL WHERE id = $1"),
    };
    if let Some(sql) = visibility {
        store::sqlx::query(sql).bind(msg_id).execute(&state.pool).await?;
    }
    let said = guard::amounts_in(&text);
    let reply = match r.intent {
        Intent::KickoffTrip => {
            // Luồng chốt 01/12: Router chỉ trích; code chuẩn hóa rồi LUÔN trả một thẻ "Mình hiểu: …" chỉ hỏi phần
            // thiếu. Quỹ chỉ tạo khi người nhắn bấm (BL §6.2), qua `POST /trips`, không qua Router.
            let budget = guarded(r.budget, &said);
            // Guard loại số LLM đọc: ô budget để trống, số đó chỉ hiện làm chữ phụ.
            let budget_hint = r.budget.filter(|_| budget.is_none());
            let days = r.days.filter(|d| (1..=14).contains(d));
            // "1-2 ngày" → người nhắn chọn một số trong khoảng; không đoán hộ.
            let day_choices: Vec<u32> = match (days, r.days_max) {
                (Some(d), Some(max)) if max > d => (d..=max.min(14)).collect(),
                (Some(d), _) => vec![d],
                (None, _) => vec![],
            };
            let depart = r.depart_in_months.filter(|m| (1..=12).contains(m));
            let said_dest = r.destination.as_deref().map(str::trim).unwrap_or("");
            let mut conn = state.pool.acquire().await?;
            let destination =
                if said_dest.is_empty() { None } else { trips::find_destination(&mut conn, said_dest).await? };
            let people_mismatch = r.people.is_some_and(|p| p as usize != group.len());
            let split_mode = r.split_mode.map(|m| match m {
                SplitMode::Equal => "equal".to_string(),
                SplitMode::Items => "items".to_string(),
            });

            let mut understood = vec![];
            if let Some(d) = &destination {
                understood.push(d.clone());
            }
            match day_choices.as_slice() {
                [d] => understood.push(format!("{d} ngày")),
                [a, .., b] => understood.push(format!("{a}–{b} ngày")),
                [] => {}
            }
            if let Some(b) = budget {
                understood.push(match r.budget_scope {
                    Some(BudgetScope::PerPerson) => format!("{}/người", store::fmt_vnd(b)),
                    Some(BudgetScope::Total) => format!("{} cả nhóm", store::fmt_vnd(b)),
                    None => format!("budget {}", store::fmt_vnd(b)),
                });
            }
            if let Some(m) = depart {
                understood.push(format!("đi sau {m} tháng"));
            }
            if let Some(p) = r.people {
                understood.push(format!("{p} người"));
            }
            let mut lines = vec![];
            if !understood.is_empty() {
                lines.push(format!("Mình hiểu: {}.", understood.join(" · ")));
            }
            let header = lines.len();
            if destination.is_none() {
                lines.push(if said_dest.is_empty() {
                    "Mình gợi ý vài điểm vừa budget, bạn chọn một nhé.".to_string()
                } else {
                    format!("Mình chưa có giá cho {said_dest} (bản demo), bạn chọn một điểm gợi ý nhé.")
                });
            }
            if day_choices.len() != 1 {
                lines.push("Đi mấy ngày?".into());
            }
            if budget.is_none() {
                lines.push("Budget bao nhiêu?".into());
            } else if r.budget_scope.is_none() {
                lines.push(format!(
                    "Budget {} là cho cả nhóm hay mỗi người?",
                    store::fmt_vnd(budget.unwrap_or_default())
                ));
            }
            if depart.is_none() {
                lines.push("Khi nào đi? (sớm nhất 1 tháng nữa)".into());
            }
            if let Some(p) = r.people.filter(|_| people_mismatch) {
                lines.push(format!("Nhóm có {} người, bạn nói {p} người. Ai đi chuyến này?", group.len()));
            }
            if lines.len() == header {
                lines.push("Bạn kiểm lại rồi bấm lên kế hoạch nhé.".into());
            }
            // shortcut: dự toán gợi ý tính theo cả nhóm; chọn bớt người đi thì dự toán thật tính lại lúc lên kèo.
            let suggestions = if destination.is_none() {
                let ds: Vec<u32> = if day_choices.is_empty() { (1..=14).collect() } else { day_choices.clone() };
                trips::destination_estimates(&mut conn, group.len() as u32, &ds).await?
            } else {
                vec![]
            };
            drop(conn);
            let members: Vec<Value> = group.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect();
            json!({
                "type": "kickoff_confirm", "text": lines.join(" "),
                "form": { "destination": destination.unwrap_or_default(), "origin": r.origin,
                          "days": (day_choices.len() == 1).then(|| day_choices[0]),
                          "depart_in_months": depart, "split_mode": split_mode },
                "day_choices": day_choices, "suggestions": suggestions,
                "budget": budget, "budget_hint": budget_hint, "budget_scope": r.budget_scope,
                "people_said": r.people, "ask_people": people_mismatch, "members": members,
            })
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
        Intent::BillException => match req.fund_id {
            Some(fund_id) => expenses::exception_from_chat(&state, &ctx, fund_id, &text).await?,
            None => json!({ "type": "text", "text": "Bạn nhắn trong quỹ chuyến đi để mình chỉnh bill nhé." }),
        },
        // Cần thêm thời gian / hỏi tình hình: đọc đúng bảng quỹ người hỏi được xem (GET /funds/:id), mọi số do code tính.
        Intent::NeedTime | Intent::QueryStatus => match req.fund_id {
            Some(fund_id) => {
                let Json(f) = funds::get(State(state.clone()), ctx, Path(fund_id)).await?;
                status_reply(r.intent, &f)
            }
            None => json!({ "type": "text", "text": "Bạn nhắn trong quỹ đang góp để mình xem phần của bạn nhé." }),
        },
        Intent::EditPlan => match req.fund_id {
            Some(fund_id) => plan_edit::from_text(&state, &ctx, fund_id, &text).await?.1,
            None => json!({ "type": "text", "text": "Bạn nhắn trong chuyến đi đang vote kế hoạch để mình sửa nhé." }),
        },
        Intent::Other => {
            json!({ "type": "text", "text": "Mình giúp được hai việc: lên kèo chuyến đi chung và lập quỹ góp. \
Thử nhắn: \"Đi Đà Lạt 3 ngày, 3tr/người, 2 tháng nữa\" hoặc \"Góp mừng cưới anh Tuấn 500k/người, hạn thứ 6\"." })
        }
    };
    Ok(Json(json!({ "intent": r.intent, "fallback": false, "reply": reply })))
}
