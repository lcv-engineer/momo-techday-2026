//! `POST /agent/message` (TS §5): lưu câu → Router → Guard → code dựng proposal hoặc kế hoạch.
//!
//! Lưu câu người dùng thất bại thì trả lỗi thật và không gọi LLM. LLM lỗi thì trả form thủ công.
//!
//! Ý định đang chờ (ai-agents §15.1 mục 3, §15.2 mục 3; quyết định 01/12): thiếu thông tin thì agent hỏi lại và
//! nhớ phần đã có; lượt sau Router thấy phần đó, code gộp các trường qua các lượt. Mỗi (người, quỹ) tối đa một,
//! hết hạn 30 phút giờ sandbox, "thôi" / "hủy" để bỏ. Hỏi tối đa 2 lần (BL §6.2), vẫn thiếu thì hiện form điền sẵn.

use ai::router::{BudgetScope, Intent, Occasion as RouterOccasion, Route, SplitMode, Transport};
use axum::{extract::State, Json};
use chrono::{DateTime, Duration, Utc};
use domain::{guard, Amount};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::{
        access::member_role,
        expenses,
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
        "budget" => "budget",
        "depart_in_months" => "khi nào đi",
        "title" => "tên quỹ",
        "amount_per_member" => "số tiền mỗi người",
        "deadline_days" => "hạn góp",
        _ => "thông tin khác",
    }
}

fn ask(missing: &[&str]) -> Value {
    json!({ "type": "ask", "text": format!("Mình cần thêm: {}.", labels(missing)), "missing": missing })
}

/// Guard: số tiền Router trả về phải có trong câu người dùng (ai-agents §15.1 mục 4). Không có thì bỏ.
fn guarded(amount: Option<i64>, said: &[i64]) -> Option<i64> {
    amount.filter(|a| said.contains(a))
}

/// Số lần agent hỏi lại tối đa (BL §6.2); lần sau đó hiện form điền sẵn.
const MAX_ASKS: i32 = 2;
/// Ý định đang chờ hết hạn sau 30 phút giờ sandbox (quyết định 01/12).
const PENDING_MINUTES: i64 = 30;

/// Câu bỏ yêu cầu đang dở.
fn is_cancel(text: &str) -> bool {
    let t = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    matches!(t.as_str(), "thôi" | "hủy" | "huỷ" | "thôi khỏi" | "hủy bỏ" | "huỷ bỏ")
}

/// Gộp lượt này vào ý định đang chờ: trường lượt này không nói thì lấy từ lượt trước.
fn merge(mut r: Route, prev: &Route) -> Route {
    r.title = r.title.or_else(|| prev.title.clone());
    r.occasion = r.occasion.or(prev.occasion);
    r.amount_per_member = r.amount_per_member.or(prev.amount_per_member);
    r.deadline_days = r.deadline_days.or(prev.deadline_days);
    r.destination = r.destination.or_else(|| prev.destination.clone());
    r.origin = r.origin.or_else(|| prev.origin.clone());
    r.people = r.people.or(prev.people);
    r.days = r.days.or(prev.days);
    r.budget = r.budget.or(prev.budget);
    r.budget_scope = r.budget_scope.or(prev.budget_scope);
    r.depart_in_months = r.depart_in_months.or(prev.depart_in_months);
    r.split_mode = r.split_mode.or(prev.split_mode);
    r.transport = r.transport.or(prev.transport);
    r
}

/// Giá trị `KickoffForm::transport`; `None` = gợi ý theo quãng đường.
fn transport_str(t: Option<Transport>) -> Option<String> {
    t.map(|t| match t {
        Transport::Bus => "bus".into(),
        Transport::Flight => "flight".into(),
    })
}

struct Pending {
    route: Route,
    said: Vec<i64>,
    asks: i32,
}

async fn load_pending(
    conn: &mut store::sqlx::PgConnection,
    user: Uuid,
    scope: Uuid,
    now: DateTime<Utc>,
) -> ApiResult<Option<Pending>> {
    store::sqlx::query("DELETE FROM pending_intents WHERE user_id = $1 AND expires_at_sim <= $2")
        .bind(user)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    let row: Option<(Value, Vec<i64>, i32)> =
        store::sqlx::query_as("SELECT route, said, asks FROM pending_intents WHERE user_id = $1 AND scope = $2")
            .bind(user)
            .bind(scope)
            .fetch_optional(&mut *conn)
            .await?;
    // Dòng hỏng (khuôn Route đổi) thì coi như không có.
    Ok(row.and_then(|(v, said, asks)| serde_json::from_value(v).ok().map(|route| Pending { route, said, asks })))
}

async fn clear_pending(state: &AppState, user: Uuid, scope: Uuid) -> ApiResult<()> {
    store::sqlx::query("DELETE FROM pending_intents WHERE user_id = $1 AND scope = $2")
        .bind(user)
        .bind(scope)
        .execute(&state.pool)
        .await?;
    Ok(())
}

/// Còn thiếu thông tin: hỏi lại và nhớ phần đã có; đã hỏi đủ `MAX_ASKS` lần thì bỏ ý định chờ và trả form điền sẵn.
#[allow(clippy::too_many_arguments)]
async fn follow_up(
    state: &AppState,
    user: Uuid,
    scope: Uuid,
    r: &Route,
    said: &[i64],
    asks: i32,
    missing: &[&str],
    now: DateTime<Utc>,
) -> ApiResult<Value> {
    if asks >= MAX_ASKS {
        clear_pending(state, user, scope).await?;
        let text = format!("Mình vẫn thiếu: {}. Bạn điền nốt trong form nhé.", labels(missing));
        return Ok(match r.intent {
            Intent::KickoffTrip => json!({
                "type": "form", "text": text, "forms": ["kickoff_trip"],
                "prefill": { "destination": r.destination, "days": r.days, "depart_in_months": r.depart_in_months,
                             "budget": guarded(r.budget, said), "budget_scope": r.budget_scope },
            }),
            Intent::EditPlan => json!({ "type": "text",
                "text": "Bạn nhắn lại thay đổi cụ thể nhé, ví dụ “đổi sang Nha Trang” hoặc “đi 4 ngày”." }),
            _ => json!({ "type": "form", "text": text, "forms": ["create_fund"] }),
        });
    }
    store::sqlx::query(
        "INSERT INTO pending_intents (user_id, scope, route, said, asks, expires_at_sim) VALUES ($1,$2,$3,$4,$5,$6)
         ON CONFLICT (user_id, scope) DO UPDATE
            SET route = EXCLUDED.route, said = EXCLUDED.said, asks = EXCLUDED.asks, expires_at_sim = EXCLUDED.expires_at_sim",
    )
    .bind(user)
    .bind(scope)
    .bind(json!(r))
    .bind(said)
    .bind(asks + 1)
    .bind(now + Duration::minutes(PENDING_MINUTES))
    .execute(&state.pool)
    .await?;
    Ok(ask(missing))
}

fn labels(missing: &[&str]) -> String {
    missing.iter().map(|m| label(m)).collect::<Vec<_>>().join(", ")
}

type DraftTrip = (Uuid, String, String, i32, i64, Option<DateTime<Utc>>, String);

/// UC10 chỉnh kế hoạch bằng lời (đúng phạm vi sơ đồ use case: giai đoạn 1, quỹ còn nháp). Câu nói giá trị mới cho
/// điểm đến, số ngày, ngân sách hoặc thời gian đi → lập lại kế hoạch, dự toán, mức góp và mở biểu quyết mới thay kế
/// hoạch cũ (`trips::kickoff` với `replaces_fund_id`). Câu chưa nói đổi gì → hỏi lại, nhớ ý định đang chờ.
#[allow(clippy::too_many_arguments)]
async fn edit_plan(
    state: &AppState,
    ctx: &Ctx,
    fund_id: Option<Uuid>,
    r: &Route,
    said: &[i64],
    asks: i32,
    scope: Uuid,
    now: DateTime<Utc>,
) -> ApiResult<Value> {
    // Kế hoạch nháp gần nhất của người nhắn (hoặc đúng quỹ đang mở).
    let trip: Option<DraftTrip> = store::sqlx::query_as(
        "SELECT f.id, COALESCE(t.destination, ''), t.origin, t.days, t.budget_per_person, t.depart_sim, f.split_mode
           FROM funds f JOIN trips t ON t.fund_id = f.id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $2 AND m.left_at IS NULL
          WHERE f.session_id = $1 AND f.kind = 'trip' AND f.status = 'draft' AND t.phase = 'planning'
            AND ($3::uuid IS NULL OR f.id = $3)
          ORDER BY f.created_at_sim DESC LIMIT 1",
    )
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(fund_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((old, destination, origin, days, budget_pp, depart, split_mode)) = trip else {
        return Ok(json!({ "type": "text", "text":
            "Chỉ sửa được kế hoạch đang chờ biểu quyết (quỹ chưa lập). Hiện không có kế hoạch nào như vậy." }));
    };
    let new_dest =
        r.destination.as_deref().map(str::trim).filter(|d| !d.is_empty() && !d.eq_ignore_ascii_case(&destination));
    let new_days = r.days.filter(|d| *d as i32 != days);
    let new_budget = guarded(r.budget, said);
    if new_dest.is_none()
        && new_days.is_none()
        && new_budget.is_none()
        && r.depart_in_months.is_none()
        && r.transport.is_none()
    {
        let mut reply = follow_up(state, ctx.user.0, scope, r, said, asks, &["destination"], now).await?;
        if reply["type"] == "ask" {
            reply["text"] = json!(format!(
                "Bạn muốn đổi gì trong kế hoạch {destination}: điểm đến, số ngày, ngân sách, thời gian đi hay đi xe / máy bay? Ví dụ: “đổi sang Nha Trang”."
            ));
        }
        return Ok(reply);
    }
    clear_pending(state, ctx.user.0, scope).await?;
    let members: Vec<(Uuid,)> =
        store::sqlx::query_as("SELECT user_id FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
            .bind(old)
            .fetch_all(&state.pool)
            .await?;
    // Giữ thời gian đi cũ nếu câu không nói: số tháng từ hôm nay tới ngày đi cũ (1..12).
    let months = r
        .depart_in_months
        .unwrap_or_else(|| depart.map_or(3, |d| ((d - now).num_days() as f64 / 30.0).round().clamp(1.0, 12.0) as u32));
    // Chỉ đổi cách tính ngân sách khi câu nói ngân sách mới; không thì giữ budget mỗi người cũ.
    let total = new_budget.is_some() && r.budget_scope == Some(BudgetScope::Total);
    let budget = new_budget.map(Amount::new).transpose()?;
    let form = KickoffForm {
        destination: new_dest.map(str::to_string).unwrap_or(destination),
        origin: Some(origin),
        days: new_days.unwrap_or(days as u32),
        budget_per_person: if total { None } else { Some(budget.unwrap_or(Amount::new(budget_pp)?)) },
        budget_total: if total { budget } else { None },
        depart_in_months: months,
        split_mode: Some(split_mode),
        member_ids: members.into_iter().map(|m| m.0).collect(),
        transport: transport_str(r.transport),
        // Đổi budget → 3 gói cho nhóm bầu (quyết định 02/12).
        packages: new_budget.is_some(),
        selection: None,
        replaces_fund_id: Some(old),
    };
    kickoff(state, ctx, form).await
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

    let group: Vec<(Uuid, String)> = store::sqlx::query_as(
        "SELECT id, display_name FROM users WHERE session_id = $1 AND kind = 'personal' ORDER BY display_name",
    )
    .bind(ctx.session.id)
    .fetch_all(&mut *conn)
    .await?;
    let names: Vec<String> = group.iter().map(|n| n.1.clone()).collect();
    let user = ctx.user.0;
    let scope = req.fund_id.unwrap_or(Uuid::nil());
    let pending = load_pending(&mut conn, user, scope, now).await?;
    drop(conn);
    if pending.is_some() && is_cancel(&text) {
        clear_pending(&state, user, scope).await?;
        let reply = json!({ "type": "text", "text": "Mình đã bỏ yêu cầu đang dở." });
        return Ok(Json(json!({ "intent": "other", "fallback": false, "reply": reply })));
    }
    let today = store::vn_time(now).format("%Y-%m-%d").to_string();
    let llm = state.llm_for(ctx.session.id).await;
    let out = ai::router::route(llm.as_ref(), &text, &today, &names, pending.as_ref().map(|p| &p.route)).await;
    state.log_llm(ctx.session.id, ai::router::ROUTE, llm.as_ref(), &out).await;
    if out.fallback_used {
        return Ok(Json(json!({
            "intent": "other", "fallback": true,
            "reply": { "type": "form", "text": "Mình chưa xử lý được câu này. Bạn điền form bên dưới nhé.",
                       "forms": ["kickoff_trip", "create_fund"] },
        })));
    }
    let mut said = guard::amounts_in(&text);
    let mut r: Route = out.value;
    let mut asks = 0;
    if let Some(p) = pending {
        // Câu không gắn được vào yêu cầu đang dở (Router trả other) → vẫn hỏi lại phần còn thiếu.
        if r.intent == Intent::Other {
            r.intent = p.route.intent;
        }
        // Đang chờ câu trả lời cho việc sửa kế hoạch: "Nha Trang" có thể bị Router hiểu là lên kèo mới.
        if p.route.intent == Intent::EditPlan && r.intent == Intent::KickoffTrip {
            r.intent = Intent::EditPlan;
        }
        if r.intent == p.route.intent {
            r = merge(r, &p.route);
            said.extend(p.said);
            asks = p.asks;
        }
    }
    let reply = match r.intent {
        Intent::KickoffTrip => {
            let budget = guarded(r.budget, &said);
            let mut missing = vec![];
            if r.destination.as_deref().map(str::trim).unwrap_or("").is_empty() {
                missing.push("destination");
            }
            if r.days.is_none() {
                missing.push("days");
            }
            if budget.is_none() {
                missing.push("budget");
            }
            if r.depart_in_months.is_none() {
                missing.push("depart_in_months");
            }
            let split_mode = r.split_mode.map(|m| match m {
                SplitMode::Equal => "equal".to_string(),
                SplitMode::Items => "items".to_string(),
            });
            let people_mismatch = r.people.is_some_and(|p| p as usize != group.len());
            if !missing.is_empty() {
                follow_up(&state, user, scope, &r, &said, asks, &missing, now).await?
            } else {
                clear_pending(&state, user, scope).await?;
                // Thẻ đề xuất (quyết định 02/12): địa điểm + giá vé, phương tiện + giá, hạng chỗ ở và ăn uống, tick sẵn
                // phần vừa budget; người lên kèo chỉnh rồi bấm "Lên kế hoạch" (đi thẳng `POST /trips`, không qua Router).
                // Hỏi thêm bằng nút khi cần: ai đi, budget cho ai.
                let amount = budget.unwrap_or_default();
                let mut questions = vec![];
                if let Some(p) = r.people.filter(|_| people_mismatch) {
                    questions.push(format!("Nhóm có {} người, bạn nói {p} người. Ai đi chuyến này?", group.len()));
                }
                if r.budget_scope.is_none() {
                    questions.push(format!("Budget {} là cho cả nhóm hay mỗi người?", store::fmt_vnd(amount)));
                }
                questions.push(
                    "Mình đề xuất địa điểm, phương tiện và chỗ ở vừa budget (đã tick sẵn). Bạn chỉnh rồi bấm “Lên kế hoạch” nhé."
                        .into(),
                );
                let members: Vec<Value> = group.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect();
                json!({
                    "type": "kickoff_confirm", "text": questions.join(" "),
                    "form": { "destination": r.destination, "origin": r.origin, "days": r.days,
                              "depart_in_months": r.depart_in_months, "split_mode": split_mode,
                              "transport": transport_str(r.transport) },
                    "budget": amount, "budget_scope": r.budget_scope, "people_said": r.people,
                    "ask_people": people_mismatch, "members": members,
                })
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
                follow_up(&state, user, scope, &r, &said, asks, &missing, now).await?
            } else {
                clear_pending(&state, user, scope).await?;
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
        Intent::EditPlan => edit_plan(&state, &ctx, req.fund_id, &r, &said, asks, scope, now).await?,
        Intent::BookItems => match req.fund_id {
            Some(fund_id) => booking_list(&state, &ctx, fund_id).await?,
            None => json!({ "type": "text", "text": "Bạn mở quỹ chuyến đi rồi nhắn lại để chọn vé cần mua nhé." }),
        },
        Intent::BillException => match req.fund_id {
            Some(fund_id) => expenses::exception_from_chat(&state, &ctx, fund_id, &text).await?,
            None => json!({ "type": "text", "text": "Bạn nhắn trong quỹ chuyến đi để mình chỉnh bill nhé." }),
        },
        _ => json!({ "type": "text", "text": "Việc này mình chưa làm được trong bản demo." }),
    };
    Ok(Json(json!({ "intent": r.intent, "fallback": false, "reply": reply })))
}

/// "mua vé" (BL §7.5 UC6, quyết định 02/12): chủ quỹ nhận danh sách tick chọn các món đặt được trong kế hoạch;
/// thành viên chỉ được chỉ sang tab Kế hoạch để xem món nào đã mua.
async fn booking_list(state: &AppState, ctx: &Ctx, fund_id: Uuid) -> ApiResult<Value> {
    let row: Option<(Uuid, String)> = store::sqlx::query_as(
        "SELECT f.owner_id, f.status FROM funds f JOIN fund_members m ON m.fund_id = f.id
          WHERE f.id = $1 AND f.session_id = $2 AND f.kind = 'trip' AND m.user_id = $3 AND m.left_at IS NULL",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&state.pool)
    .await?;
    let Some((owner, status)) = row else {
        return Ok(json!({ "type": "text", "text": "Bạn nhắn trong quỹ chuyến đi để chọn vé cần mua nhé." }));
    };
    if owner != ctx.user.0 {
        return Ok(json!({ "type": "text",
            "text": "Chủ quỹ là người đặt vé cho cả nhóm. Bạn xem món nào đã mua ở tab Kế hoạch nhé." }));
    }
    if status == "draft" {
        return Ok(json!({ "type": "text",
            "text": "Kế hoạch chưa được nhóm thông qua nên chưa mua được. Mua được khi quỹ đã lập." }));
    }
    Ok(json!({ "type": "booking_list", "fund_id": fund_id,
        "text": "Đây là các món trong kế hoạch đặt được bằng tiền quỹ. Tick món cần mua rồi bấm “Mua bằng tiền quỹ”." }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(v: Value) -> Route {
        let mut base = json!({
            "intent": "kickoff_trip", "title": null, "occasion": null, "amount_per_member": null, "deadline_days": null,
            "destination": null, "origin": null, "people": null, "days": null, "budget": null, "budget_scope": null,
            "depart_in_months": null, "split_mode": null, "missing": [],
        });
        for (k, val) in v.as_object().unwrap() {
            base[k] = val.clone();
        }
        serde_json::from_value(base).unwrap()
    }

    #[test]
    fn merge_keeps_earlier_fields_and_takes_new_ones() {
        // Lượt 1: "đi Đà Nẵng 3 ngày"; lượt 2: "3 triệu, tháng sau".
        let prev = route(json!({ "destination": "Đà Nẵng", "days": 3 }));
        let now = route(json!({ "budget": 3_000_000, "depart_in_months": 1 }));
        let m = merge(now, &prev);
        assert_eq!(m.destination.as_deref(), Some("Đà Nẵng"));
        assert_eq!(m.days, Some(3));
        assert_eq!(m.budget, Some(3_000_000));
        assert_eq!(m.depart_in_months, Some(1));
    }

    #[test]
    fn merge_prefers_this_turn_when_both_say() {
        let prev = route(json!({ "destination": "Đà Nẵng", "days": 3 }));
        let m = merge(route(json!({ "days": 4 })), &prev);
        assert_eq!(m.days, Some(4));
    }

    #[test]
    fn cancel_words() {
        assert!(is_cancel("thôi"));
        assert!(is_cancel(" Hủy! "));
        assert!(!is_cancel("thôi đi Đà Lạt"));
        assert!(!is_cancel("3 triệu"));
    }
}
