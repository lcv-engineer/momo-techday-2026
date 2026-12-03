//! `POST /agent/message` (TS §5): lưu câu → Router → Guard → code dựng proposal hoặc kế hoạch.
//!
//! Lưu câu người dùng thất bại thì trả lỗi thật và không gọi LLM. LLM lỗi thì trả form thủ công.
//!
//! Ý định đang chờ (ai-agents §15.1 mục 3, §15.2 mục 3; quyết định 01/12): thiếu thông tin thì agent hỏi lại và
//! nhớ phần đã có; lượt sau Router thấy phần đó, code gộp các trường qua các lượt. Mỗi (người, quỹ) tối đa một,
//! hết hạn 30 phút giờ sandbox, "thôi" / "hủy" để bỏ. Hỏi tối đa 2 lần (BL §6.2), vẫn thiếu thì hiện form điền sẵn.

use ai::router::{BudgetScope, Intent, Occasion as RouterOccasion, Route, SplitMode, Transport};
use axum::{
    extract::{Path, State},
    Json,
};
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
        expenses, funds, group, plan_edit,
        proposals::{create_fund_proposal, CreateFundForm, Occasion},
        trips::{self, kickoff, KickoffForm},
    },
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageReq {
    #[serde(default)]
    fund_id: Option<Uuid>,
    text: String,
    /// Thẻ đề xuất lên kèo đang mở trên máy người nhắn (02/12): để agent trả lời câu hỏi về budget bằng số thật.
    #[serde(default)]
    card: Option<CardCtx>,
}

/// Số liệu thẻ đề xuất do giao diện tính (cùng công thức với `POST /trips`).
#[derive(Deserialize)]
struct CardCtx {
    destination: String,
    people: u32,
    /// Budget cả nhóm đang áp trên thẻ, và tổng ước tính (gồm dự phòng) của lựa chọn hiện tại.
    budget_total: i64,
    total: i64,
    /// Budget trên thẻ đang hiểu là cho cả nhóm (`total`) hay mỗi người (`per_person`).
    scope: Option<BudgetScope>,
}

/// Làm tròn lên bậc 100.000đ để gợi ý budget mới.
fn round_up_100k(v: i64) -> i64 {
    (v + 99_999) / 100_000 * 100_000
}

/// Câu hỏi / câu sửa budget khi thẻ đề xuất đang mở (quyết định 02/12). Câu nói budget mới → đổi budget trên thẻ
/// (`card_budget`, thẻ tính lại phần tick sẵn); câu hỏi → so tổng với budget, vượt thì chỉ 2 cách: nâng budget đủ
/// lựa chọn hiện tại, hoặc chọn lại cho vừa budget; vừa thì báo còn dư bao nhiêu. Mọi số lấy từ thẻ, không đoán.
fn card_budget_reply(c: &CardCtx, r: &Route, said: &[i64]) -> Option<Value> {
    let ok = |v: i64| (0..=10_000_000_000).contains(&v);
    if c.people == 0 || c.people > 50 || !ok(c.budget_total) || !ok(c.total) {
        return None;
    }
    let n = i64::from(c.people);
    let fmt = store::fmt_vnd;
    if let Some(b) = guarded(r.budget, said) {
        let scope = r.budget_scope.or(c.scope).unwrap_or(BudgetScope::Total);
        let total = if scope == BudgetScope::PerPerson { b * n } else { b };
        return Some(json!({
            "type": "card_budget", "budget": b, "budget_scope": scope,
            "text": format!("Mình đổi budget trên thẻ thành {} cả nhóm (khoảng {}/người) và chọn lại phương tiện, chỗ ở, địa điểm cho vừa. Bạn xem lại thẻ nhé.",
                            fmt(total), fmt((total + n - 1) / n)),
        }));
    }
    let over = c.total - c.budget_total;
    let text = if over > 0 {
        let raise = round_up_100k(c.total);
        format!(
            "Lựa chọn hiện tại cho {} là {}, vượt budget {} khoảng {}. Có 2 cách: (1) nâng budget lên {} (khoảng {}/người), bấm “Nâng budget” trên thẻ hoặc nhắn số mới; (2) giữ budget, bấm “Chọn lại cho vừa budget” để mình đổi sang phương tiện, chỗ ở, ăn uống rẻ hơn và bỏ bớt điểm đắt.",
            c.destination, fmt(c.total), fmt(c.budget_total), fmt(over), fmt(raise), fmt((raise + n - 1) / n)
        )
    } else {
        format!(
            "Lựa chọn hiện tại cho {} là {}, vừa budget {} (còn dư {}). Không cần sửa budget. Muốn đi xịn hơn thì nâng hạng chỗ ở, ăn uống hoặc tick thêm điểm trên thẻ.",
            c.destination, fmt(c.total), fmt(c.budget_total), fmt(-over)
        )
    };
    Some(json!({ "type": "text", "text": text }))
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

/// Câu chào (03/12): "hello", "hi", "chào bạn", "xin chào thủ quỹ"... → agent tự giới thiệu.
fn is_greeting(text: &str) -> bool {
    let t = trips::fold(text);
    const EXACT: [&str; 8] = ["hi", "hii", "hey", "alo", "helo", "hello", "halo", "e"];
    const START: [&str; 4] = ["chao", "xinchao", "hello", "helo"];
    !t.is_empty() && t.len() <= 24 && (EXACT.contains(&t.as_str()) || START.iter().any(|s| t.starts_with(s)))
}

/// Agent làm được gì (03/12): dùng khi chào và khi chưa hiểu câu nhắn.
const CAN_DO: &str = "Mình có thể giúp nhóm bạn:
• Lên kế hoạch chuyến đi chung: lịch trình, vé xe / tàu / máy bay, chỗ ở, dự toán
• Lập quỹ góp, nhắc mọi người góp đúng hạn
• Đặt vé bằng tiền quỹ, chia bill, tất toán cuối chuyến
• Góp quỹ cho dịp khác: mừng cưới, sinh nhật, thăm hỏi
Thử nhắn: \"Đi Đà Lạt 3 ngày, 3tr/người, 2 tháng nữa\" hoặc \"Góp mừng cưới anh Tuấn 500k/người, hạn thứ 6\".";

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
    r.depart_in_days = r.depart_in_days.or(prev.depart_in_days);
    r.split_mode = r.split_mode.or(prev.split_mode);
    r.transport = r.transport.or(prev.transport);
    r
}

/// Giá trị `KickoffForm::transport`; `None` = gợi ý theo quãng đường.
/// Số ngày từ hôm nay tới thứ Bảy gần nhất (giờ Việt Nam); hôm nay thứ Bảy / Chủ nhật thì thứ Bảy tuần sau.
fn weekend_in_days(now: DateTime<Utc>) -> u32 {
    use chrono::Datelike;
    let wd = store::vn_time(now).weekday().num_days_from_monday(); // 0 = thứ Hai … 5 = thứ Bảy
    if wd >= 5 {
        12 - wd
    } else {
        5 - wd
    }
}

fn transport_str(t: Option<Transport>) -> Option<String> {
    t.map(|t| match t {
        Transport::Bus => "bus".into(),
        Transport::Flight => "flight".into(),
        Transport::Train => "train".into(),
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
                             "depart_in_days": r.depart_in_days,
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
        && r.depart_in_days.is_none()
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
        depart_in_days: r.depart_in_days.filter(|d| (1..=60).contains(d)),
        split_mode: Some(split_mode),
        member_ids: members.into_iter().map(|m| m.0).collect(),
        transport: transport_str(r.transport),
        // Đổi budget → 3 gói cho nhóm bầu (quyết định 02/12).
        packages: new_budget.is_some(),
        selection: None,
        carry_from: None,
        replaces_fund_id: Some(old),
    };
    kickoff(state, ctx, form).await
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
        "SELECT u.id, u.display_name FROM users u JOIN group_members g ON g.session_id = u.session_id AND g.user_id = u.id
          WHERE u.session_id = $1 ORDER BY u.display_name",
    )
    .bind(ctx.session.id)
    .fetch_all(&mut *conn)
    .await?;
    let names: Vec<String> = group.iter().map(|n| n.1.clone()).collect();
    let user = ctx.user.0;
    // Nhóm (quyết định 02/12): chưa được chủ quỹ thêm vào nhóm thì chưa dùng agent của nhóm.
    if !group.iter().any(|g| g.0 == user) {
        let reply = json!({ "type": "text", "text": "Bạn chưa ở trong nhóm. Chờ chủ quỹ thêm bạn vào nhóm nhé." });
        return Ok(Json(json!({ "intent": "other", "fallback": false, "reply": reply })));
    }
    let owner = group::owner_of(&mut conn, ctx.session.id).await?;
    let scope = req.fund_id.unwrap_or(Uuid::nil());
    let pending = load_pending(&mut conn, user, scope, now).await?;
    // Đang trả lời câu hỏi lại của UC10 thì không chuyển sang sửa hạng mục.
    let pending_is_none = pending.is_none();
    drop(conn);
    if pending.is_some() && is_cancel(&text) {
        clear_pending(&state, user, scope).await?;
        let reply = json!({ "type": "text", "text": "Mình đã bỏ yêu cầu đang dở." });
        return Ok(Json(json!({ "intent": "other", "fallback": false, "reply": reply })));
    }
    // Kèm thứ trong tuần để Router tính "cuối tuần này" ra số ngày (03/12).
    let today = store::vn_time(now).format("%Y-%m-%d (%A)").to_string();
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
    // Thẻ đề xuất đang mở: câu về budget (hỏi có cần sửa, hoặc nói budget mới) trả lời theo số của thẻ. Câu lên kèo
    // nơi khác vẫn đi luồng thường.
    if let Some(c) = &req.card {
        let same_place = r.destination.as_deref().is_none_or(|d| d.trim().eq_ignore_ascii_case(c.destination.trim()));
        let about_card = match r.intent {
            Intent::Other | Intent::EditPlan | Intent::QueryStatus => true,
            Intent::KickoffTrip => same_place && r.days.is_none(),
            _ => false,
        };
        if about_card {
            if let Some(reply) = card_budget_reply(c, &r, &said) {
                clear_pending(&state, user, scope).await?;
                return Ok(Json(json!({ "intent": r.intent, "fallback": false, "reply": reply })));
            }
        }
    }
    let reply = match r.intent {
        // Thành viên không lên kế hoạch: câu lên kèo thành đề xuất gửi chủ quỹ (quyết định 02/12).
        Intent::KickoffTrip if owner.is_some_and(|o| o != user) => {
            let mut conn = state.pool.acquire().await?;
            group::suggest_to_owner(&mut conn, &ctx, owner.unwrap_or_default(), &text).await?
        }
        Intent::KickoffTrip => {
            // Luồng chốt 01/12: Router chỉ trích; code chuẩn hóa rồi LUÔN trả một thẻ "Mình hiểu: …" chỉ hỏi phần
            // thiếu. Quỹ chỉ tạo khi người nhắn bấm (BL §6.2), qua `POST /trips`, không qua Router.
            // Đủ thông tin trên thẻ thì giao diện mở phần đề xuất (lịch chuyến, chỗ ở, địa điểm tick; 02/12).
            clear_pending(&state, user, scope).await?;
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
            // Đi gần theo ngày (03/12): "cuối tuần này" → số ngày; có thì không hỏi số tháng.
            let depart_days = r.depart_in_days.filter(|d| (1..=60).contains(d));
            let said_dest = r.destination.as_deref().map(str::trim).unwrap_or("");
            let mut conn = state.pool.acquire().await?;
            let destination =
                if said_dest.is_empty() { None } else { trips::find_destination(&mut conn, said_dest).await? };
            // Đi từ đâu (03/12): bắt buộc; câu có nói thì chuẩn hóa theo nơi có lịch chuyến, chưa có / chưa hỗ trợ thì
            // thẻ hỏi lại (không tự lấy TP.HCM nữa).
            let origins = trips::known_origins(&mut conn).await?;
            let origin = r.origin.as_deref().and_then(|o| trips::match_origin(o, &origins));
            let origin_unknown = r.origin.as_deref().map(str::trim).filter(|o| !o.is_empty() && origin.is_none());
            let people_mismatch = r.people.is_some_and(|p| p as usize != group.len());
            let split_mode = r.split_mode.map(|m| match m {
                SplitMode::Equal => "equal".to_string(),
                SplitMode::Items => "items".to_string(),
            });

            let mut understood = vec![];
            if let Some(d) = &destination {
                understood.push(d.clone());
            }
            if let Some(o) = &origin {
                understood.push(format!("đi từ {o}"));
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
            if let Some(d) = depart_days {
                understood.push(format!("đi sau {d} ngày"));
            } else if let Some(m) = depart {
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
            match (&origin, origin_unknown) {
                (None, Some(o)) => lines.push(format!(
                    "Mình chưa có lịch chuyến từ {o}, bạn chọn nơi xuất phát gần nhất ({}) nhé.",
                    origins.join(", ")
                )),
                (None, None) => lines.push("Bạn đi từ đâu?".into()),
                _ => {}
            }
            if origin.is_some() && origin.as_deref().map(trips::fold) == destination.as_deref().map(trips::fold) {
                lines.push("Điểm đến trùng nơi xuất phát, bạn chọn điểm khác nhé.".into());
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
            if depart.is_none() && depart_days.is_none() {
                lines.push("Khi nào đi?".into());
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
                "origins": origins, "origin_unknown": origin_unknown,
                "form": { "destination": destination.unwrap_or_default(), "origin": origin,
                          "days": (day_choices.len() == 1).then(|| day_choices[0]),
                          "depart_in_months": if depart_days.is_some() { None } else { depart },
                          "depart_in_days": depart_days, "split_mode": split_mode,
                          "transport": transport_str(r.transport) },
                "day_choices": day_choices, "suggestions": suggestions,
                // Số ngày tới thứ Bảy gần nhất (giờ sandbox) cho lựa chọn "Cuối tuần này" (03/12).
                "weekend_in_days": weekend_in_days(now),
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
        // Gộp 02/12: câu đổi điểm đến / số ngày / ngân sách / thời gian / xe-bay → lập kế hoạch mới (UC10, đổi ngân
        // sách thì ra 3 gói); câu thêm / bỏ hạng mục ("bỏ vé tham quan", "thêm BBQ") → chủ kèo sửa ngay trên kế hoạch
        // đang vote (`plan_edit`).
        Intent::EditPlan => {
            let big = r.destination.is_some()
                || r.days.is_some()
                || guarded(r.budget, &said).is_some()
                || r.depart_in_months.is_some()
                || r.depart_in_days.is_some();
            // Chỉ đổi phương tiện, kế hoạch đang vote: ai cũng nhắn được; agent hỏi lại đổi sang gì và đưa lịch
            // chuyến, chọn xong thì mở phiếu cho cả nhóm (quyết định 02/12).
            if let (false, Some(t), Some(fund_id), true) = (big, r.transport, req.fund_id, pending_is_none) {
                let reply =
                    plan_edit::transport_choices(&state, &ctx, fund_id, transport_str(Some(t)).as_deref()).await?;
                if reply["type"] == "transport_change" {
                    return Ok(Json(json!({ "intent": r.intent, "fallback": false, "reply": reply })));
                }
            }
            let reshape = big || r.transport.is_some();
            // Đổi điểm đến / ngày / budget là việc của chủ quỹ: thành viên nhắn thì gửi đề xuất (quyết định 02/12).
            if reshape && owner.is_some_and(|o| o != user) {
                let mut conn = state.pool.acquire().await?;
                return Ok(Json(json!({ "intent": r.intent, "fallback": false,
                    "reply": group::suggest_to_owner(&mut conn, &ctx, owner.unwrap_or_default(), &text).await? })));
            }
            match (reshape, req.fund_id) {
                (false, Some(fund_id)) if pending_is_none => {
                    plan_edit::from_text(&state, &ctx, fund_id, &text).await?.1
                }
                _ => edit_plan(&state, &ctx, req.fund_id, &r, &said, asks, scope, now).await?,
            }
        }
        Intent::BookItems => match req.fund_id {
            Some(fund_id) => booking_list(&state, &ctx, fund_id).await?,
            None => json!({ "type": "text", "text": "Bạn mở quỹ chuyến đi rồi nhắn lại để chọn vé cần mua nhé." }),
        },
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
        Intent::Other => {
            let text = if is_greeting(&text) {
                let name = group.iter().find(|(id, _)| *id == user).map(|(_, n)| format!(" {n}")).unwrap_or_default();
                format!("Chào{name}! Mình là Thủ quỹ AI, trợ lý quản lý quỹ nhóm của bạn trên ví. {CAN_DO}")
            } else {
                format!("Mình chưa hiểu ý bạn lắm. {CAN_DO}")
            };
            json!({ "type": "text", "text": text })
        }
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

    #[test]
    fn greetings_are_recognised() {
        for t in ["helo", "Hello!", "hi", "Chào bạn", "xin chào Thủ quỹ", "alo"] {
            assert!(is_greeting(t), "{t}");
        }
        for t in ["Đi Đà Lạt 3 ngày", "chia bill giúp", "hôm nay góp chưa"] {
            assert!(!is_greeting(t), "{t}");
        }
    }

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

    fn card(total: i64) -> CardCtx {
        CardCtx {
            destination: "Đà Lạt".into(),
            people: 5,
            budget_total: 15_000_000,
            total,
            scope: Some(BudgetScope::Total),
        }
    }

    #[test]
    fn budget_question_on_open_card_uses_card_numbers() {
        // "t có cần fix lại budget ko": vượt → chỉ 2 cách, số nâng làm tròn lên 100k.
        let r = route(json!({ "intent": "other" }));
        let v = card_budget_reply(&card(28_380_000), &r, &[]).unwrap();
        let t = v["text"].as_str().unwrap();
        assert!(
            t.contains("vượt budget 15.000.000đ khoảng 13.380.000đ") && t.contains("nâng budget lên 28.400.000đ"),
            "{t}"
        );
        assert!(t.contains("Chọn lại cho vừa budget"));
        // Vừa budget → không cần sửa, báo phần dư.
        let v = card_budget_reply(&card(14_000_000), &r, &[]).unwrap();
        assert!(v["text"].as_str().unwrap().contains("còn dư 1.000.000đ"));
        // Nói budget mới (số có trong câu) → đổi budget trên thẻ; số không có trong câu thì không dùng.
        let r = route(json!({ "intent": "edit_plan", "budget": 6_000_000, "budget_scope": "per_person" }));
        let v = card_budget_reply(&card(28_380_000), &r, &[6_000_000]).unwrap();
        assert_eq!(v["type"], "card_budget");
        assert!(v["text"].as_str().unwrap().contains("30.000.000đ cả nhóm"));
        assert_eq!(card_budget_reply(&card(28_380_000), &r, &[]).unwrap()["type"], "text");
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
