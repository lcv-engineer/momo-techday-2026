//! Đổi kế hoạch chuyến đi bằng chat (quyết định 02/12): ai trong nhóm cũng nhắn được, khi nhóm đang vote kế hoạch.
//! Agent hỏi lại cho rõ (đổi vé thì đưa lịch chuyến xe / tàu / máy bay để chọn), rồi mở phiếu `plan_change` cho cả
//! nhóm. Phần đổi tính giá sẵn lúc mở phiếu; phiếu qua thì store áp, tính lại dự toán, mức góp và vote lại kế hoạch.
//! - Câu thêm / bỏ hạng mục → thẻ xác nhận (proposal `edit_plan`), bấm Xác nhận = mở phiếu.
//! - Câu đổi vé → thẻ chọn chuyến (`transport_change`), bấm "Mở phiếu cho cả nhóm" = `POST /trips/:id/plan/transport`.
//!
//! Giá do code tính: hạng mục trong danh mục theo giá seed, ăn uống theo giá ước tính mỗi người mỗi ngày;
//! hạng mục ngoài danh mục phải có số tiền ghi trong câu người dùng.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use domain::{guard, plan};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use store::{fmt_vnd, sqlx::PgConnection, NewVote};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::trips::{
        catalog_kind, category_label, fold, load_pricing, plan_stops, retime, sight_json, swap_sight, trips_by_kind,
        Pricing, BUFFER_PCT, DEFAULT_ORIGIN, FUND_CAP, VOTE_HOURS,
    },
    state::AppState,
};

/// Một hạng mục thêm: theo mã danh mục; hoặc theo loại (ăn uống lấy giá ước tính); hoặc tên + số tiền cả nhóm.
#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct AddReq {
    #[serde(default)]
    pub catalog_id: Option<Uuid>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub amount: Option<i64>,
}

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct ChangeReq {
    #[serde(default)]
    pub remove: Vec<Uuid>,
    #[serde(default)]
    pub add: Vec<AddReq>,
}

/// Chuyến đi đang đổi được: quỹ nháp, vote kế hoạch mới nhất còn mở, người gọi đang trong quỹ.
pub struct Editable {
    destination: String,
    origin: String,
    days: u32,
    lock: DateTime<Utc>,
    plan_days: Value,
    /// Quỹ đã lập, đang góp (03/12): đổi được tới trước ngày đi, mức góp tính lại cho các kỳ còn lại.
    active: bool,
}

/// `lock = true` khóa dòng quỹ để hai lần đổi không chồng nhau.
pub async fn editable(conn: &mut PgConnection, ctx: &Ctx, fund_id: Uuid, lock: bool) -> ApiResult<Editable> {
    type Row = (String, String, String, i32, DateTime<Utc>, Option<String>, Option<Value>, Option<DateTime<Utc>>);
    let sql = format!(
        "SELECT f.status, COALESCE(t.destination, ''), t.origin, t.days, f.deadline_sim, v.status, t.plan, t.depart_sim
           FROM funds f JOIN trips t ON t.fund_id = f.id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3 AND m.left_at IS NULL
           LEFT JOIN LATERAL (SELECT status FROM votes WHERE fund_id = f.id AND subject = 'plan'
                               ORDER BY closes_at_sim DESC LIMIT 1) v ON true
          WHERE f.id = $1 AND f.session_id = $2 {}",
        if lock { "FOR UPDATE OF f" } else { "" }
    );
    let row: Option<Row> = store::sqlx::query_as(&sql)
        .bind(fund_id)
        .bind(ctx.session.id)
        .bind(ctx.user.0)
        .fetch_optional(&mut *conn)
        .await?;
    let (status, destination, origin, days, lock, vote_status, plan_days, depart) =
        row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    let before_trip = depart.is_some_and(|d| ctx.session.now() < d);
    let active = match (status.as_str(), vote_status.as_deref()) {
        ("draft", Some("open")) => false,
        ("collecting", _) if before_trip => true,
        ("collecting", _) => return Err(ApiError::Conflict("đã tới ngày đi, không đổi kế hoạch được nữa")),
        _ => return Err(ApiError::Conflict("chỉ đổi được kế hoạch khi nhóm đang vote kế hoạch hoặc đang góp quỹ")),
    };
    Ok(Editable {
        destination,
        origin: if origin.trim().is_empty() { DEFAULT_ORIGIN.into() } else { origin },
        days: days as u32,
        lock,
        plan_days: plan_days.unwrap_or(Value::Null),
        active,
    })
}

async fn pricing_of(conn: &mut PgConnection, e: &Editable) -> ApiResult<Pricing> {
    load_pricing(conn, &e.destination, &e.origin).await?.ok_or(ApiError::NotFound("chưa có giá cho điểm đến này"))
}

/// Một hạng mục đang có (không gồm dự phòng).
struct Item {
    id: Uuid,
    category: String,
    name: String,
    amount: i64,
    catalog_id: Option<Uuid>,
}

async fn items(conn: &mut PgConnection, fund_id: Uuid) -> ApiResult<Vec<Item>> {
    let rows: Vec<(Uuid, String, String, i64, Option<Uuid>)> = store::sqlx::query_as(
        "SELECT id, category, name, est_amount, catalog_id FROM plan_items
          WHERE fund_id = $1 AND category <> 'buffer' AND status <> 'cancelled' ORDER BY est_amount DESC",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, category, name, amount, catalog_id)| Item { id, category, name, amount, catalog_id })
        .collect())
}

async fn people(conn: &mut PgConnection, fund_id: Uuid) -> ApiResult<u32> {
    let (n,): (i64,) =
        store::sqlx::query_as("SELECT COUNT(*) FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    Ok(n as u32)
}

/// Dòng mới đã có giá: (loại, tên, mã danh mục, số tiền).
type NewLine = (String, String, Option<Uuid>, i64);

/// Giá ước tính mỗi người mỗi ngày của `category`, khi kế hoạch chưa có dòng ước tính loại đó.
fn per_day_free(p: &Pricing, have: &[Item], category: &str) -> Option<i64> {
    let taken = have.iter().any(|i| i.category == category && i.catalog_id.is_none());
    p.per_day.iter().find(|(c, _)| c == category).map(|x| x.1).filter(|_| !taken)
}

fn price_adds(p: &Pricing, have: &[Item], adds: &[AddReq], people: u32, days: u32) -> ApiResult<Vec<NewLine>> {
    let mut out: Vec<NewLine> = vec![];
    for a in adds {
        if let Some(id) = a.catalog_id {
            let c = p
                .catalog
                .iter()
                .find(|c| c.id == id)
                .ok_or(ApiError::Unprocessable("hạng mục không có trong danh mục của điểm đến".into()))?;
            if have.iter().any(|i| i.catalog_id == Some(id)) || out.iter().any(|l| l.2 == Some(id)) {
                return Err(ApiError::Unprocessable(format!("{} đã có trong kế hoạch", c.name)));
            }
            out.push((
                crate::routes::trips::category_of(&c.kind).into(),
                c.name.clone(),
                Some(id),
                plan::line_cost(&c.kind, c.price, people, days),
            ));
            continue;
        }
        let category = a.category.as_deref().unwrap_or_default();
        if !["transport", "stay", "food", "activity"].contains(&category) {
            return Err(ApiError::BadRequest("category là transport, stay, food hoặc activity".into()));
        }
        let name: String = a.name.as_deref().unwrap_or_default().trim().chars().take(100).collect();
        match a.amount {
            Some(amount) => {
                if !(1_000..=FUND_CAP).contains(&amount) {
                    return Err(ApiError::BadRequest(format!(
                        "số tiền phải trong khoảng 1.000đ..{}",
                        fmt_vnd(FUND_CAP)
                    )));
                }
                if name.is_empty() {
                    return Err(ApiError::BadRequest("cần tên hạng mục".into()));
                }
                out.push((category.into(), name, None, amount));
            }
            None => {
                let per_day = per_day_free(p, have, category)
                    .filter(|_| !out.iter().any(|l| l.0 == category && l.2.is_none()))
                    .ok_or_else(|| {
                        let what = if name.is_empty() { category_label(category, days) } else { name };
                        ApiError::Unprocessable(format!("chưa có giá cho {what}: ghi số tiền ước tính cho cả nhóm"))
                    })?;
                out.push((
                    category.into(),
                    category_label(category, days),
                    None,
                    plan::per_day_cost(per_day, people, days),
                ));
            }
        }
    }
    Ok(out)
}

/// Dự toán sau khi sửa.
struct Preview {
    removed: Vec<String>,
    total: i64,
    old_total: i64,
    monthly: i64,
    months: u32,
}

fn preview(
    have: &[Item],
    remove: &[Uuid],
    adds: &[NewLine],
    people: u32,
    lock: DateTime<Utc>,
    now: DateTime<Utc>,
) -> ApiResult<Preview> {
    if remove.iter().any(|r| !have.iter().any(|i| i.id == *r)) {
        return Err(ApiError::Conflict("kế hoạch đã đổi, mở lại màn kế hoạch rồi sửa"));
    }
    let kept: Vec<i64> = have.iter().filter(|i| !remove.contains(&i.id)).map(|i| i.amount).collect();
    if kept.is_empty() && adds.is_empty() {
        return Err(ApiError::BadRequest("kế hoạch phải còn ít nhất một hạng mục".into()));
    }
    let subtotal: Vec<i64> = kept.into_iter().chain(adds.iter().map(|l| l.3)).collect();
    let total = plan::estimate(&subtotal, BUFFER_PCT);
    let old_total = plan::estimate(&have.iter().map(|i| i.amount).collect::<Vec<_>>(), BUFFER_PCT);
    let months = store::pay_dates(now, lock).len() as u32;
    let monthly = plan::monthly_amount(total, people, months)
        .ok_or(ApiError::Unprocessable("đã qua hạn chốt, không còn kỳ góp nào".into()))?;
    let removed = have.iter().filter(|i| remove.contains(&i.id)).map(|i| i.name.clone()).collect();
    Ok(Preview { removed, total, old_total, monthly, months })
}

/// "Dự toán A → B (ước tính), mỗi người góp …/tháng trong n tháng." (hoặc "góp 1 lần …").
fn money(pv: &Preview) -> String {
    let pay = if pv.months == 0 {
        "phần chênh lệch tính lúc tất toán (không còn kỳ góp nào)".to_string()
    } else {
        store::pay_phrase(pv.monthly, pv.months)
    };
    format!("Dự toán {} → {} (ước tính), mỗi người {pay}.", fmt_vnd(pv.old_total), fmt_vnd(pv.total))
}

/// Quỹ đang góp (03/12): mức góp và số kỳ trong bản xem trước là của các kỳ còn lại (kỳ đã mở giữ số cũ).
async fn active_preview(
    conn: &mut PgConnection,
    fund_id: Uuid,
    e: &Editable,
    mut pv: Preview,
    now: DateTime<Utc>,
) -> ApiResult<Preview> {
    if e.active {
        let (m, left) = store::remaining_monthly(conn, fund_id, pv.total, now).await?;
        pv.monthly = m;
        pv.months = left;
    }
    Ok(pv)
}

fn summary(pv: &Preview, adds: &[NewLine]) -> String {
    let mut parts = vec![];
    if !pv.removed.is_empty() {
        parts.push(format!("bỏ {}", pv.removed.join(", ")));
    }
    if !adds.is_empty() {
        let names: Vec<String> = adds.iter().map(|l| format!("{} ({})", l.1, fmt_vnd(l.3))).collect();
        parts.push(format!("thêm {}", names.join(", ")));
    }
    format!("{}. {}", parts.join("; "), money(pv))
}

/// Mở phiếu `plan_change` cho cả nhóm với phần đổi đã tính giá. Trả câu trả lời cho người đề xuất.
#[allow(clippy::too_many_arguments)]
async fn open_change(
    conn: &mut PgConnection,
    ctx: &Ctx,
    fund_id: Uuid,
    summary: &str,
    remove: &[Uuid],
    adds: &[NewLine],
    plan_days: Option<Value>,
) -> ApiResult<Value> {
    let id = Uuid::new_v4();
    let now = ctx.session.now();
    let add: Vec<Value> =
        adds.iter().map(|l| json!({ "category": l.0, "name": l.1, "catalog_id": l.2, "amount": l.3 })).collect();
    store::sqlx::query(
        "INSERT INTO plan_changes (id, fund_id, proposer_id, summary, remove_ids, add_lines, plan_days, created_at_sim)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id)
    .bind(fund_id)
    .bind(ctx.user.0)
    .bind(summary)
    .bind(remove)
    .bind(Value::Array(add))
    .bind(plan_days)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    let (name,): (String,) = store::sqlx::query_as("SELECT display_name FROM users WHERE id = $1")
        .bind(ctx.user.0)
        .fetch_one(&mut *conn)
        .await?;
    let question = format!("{name} đề xuất đổi kế hoạch: {summary} Cả nhóm bầu nhé!");
    let v = NewVote {
        session_id: ctx.session.id,
        fund_id,
        subject: "plan_change",
        subject_id: Some(id),
        proposer: ctx.user.0,
        question: &question,
        closes_at_sim: now + Duration::hours(VOTE_HOURS),
        options: None,
    };
    store::open_vote_with(conn, v, now).await?;
    Ok(json!({ "type": "text",
               "text": format!("Mình đã mở phiếu cho cả nhóm: {summary} Đủ người bầu (hoặc hết 24 giờ) là có kết quả.") }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextReq {
    text: String,
}

/// `POST /trips/:fund_id/plan/edit {text}`: ô nhắn sửa kế hoạch. Trả cùng khuôn với `POST /agent/message`.
pub async fn edit_text(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<TextReq>,
) -> ApiResult<Json<Value>> {
    let text = req.text.trim();
    if text.is_empty() || text.chars().count() > 1000 {
        return Err(ApiError::BadRequest("tin nhắn phải dài 1–1000 ký tự".into()));
    }
    let (fallback, reply) = from_text(&state, &ctx, fund_id, text).await?;
    Ok(Json(json!({ "intent": "edit_plan", "fallback": fallback, "reply": reply })))
}

fn say(text: impl Into<String>) -> Value {
    json!({ "type": "text", "text": text.into() })
}

/// Câu đổi kế hoạch → thẻ xác nhận (proposal `edit_plan`, xác nhận = mở phiếu), thẻ chọn vé khi câu bỏ vé đi lại mà
/// chưa nói đổi sang gì, hoặc câu hỏi lại. Trả (LLM lỗi?, câu trả lời). Không còn vote thì trả lời bằng câu.
pub async fn from_text(state: &AppState, ctx: &Ctx, fund_id: Uuid, text: &str) -> ApiResult<(bool, Value)> {
    let mut conn = state.pool.acquire().await?;
    let e = match editable(&mut conn, ctx, fund_id, false).await {
        Ok(e) => e,
        Err(ApiError::Conflict(m)) => return Ok((false, say(format!("Mình chưa sửa được: {m}.")))),
        Err(err) => return Err(err),
    };
    let pricing = pricing_of(&mut conn, &e).await?;
    let have = items(&mut conn, fund_id).await?;
    let people = people(&mut conn, fund_id).await?;
    drop(conn);

    // Điểm trong lịch trình kể cả điểm miễn phí (không có dòng dự toán): mã "stop:<id>" để nhận câu đổi điểm.
    let stops = plan_stops(&pricing, &e.plan_days);
    let mut entries: Vec<ai::plan_edit::Entry> = have
        .iter()
        .map(|i| ai::plan_edit::Entry { id: i.id.to_string(), category: i.category.clone(), name: i.name.clone() })
        .collect();
    entries.extend(stops.iter().filter(|c| !have.iter().any(|i| i.catalog_id == Some(c.id))).map(|c| {
        ai::plan_edit::Entry { id: format!("stop:{}", c.id), category: "activity".into(), name: c.name.clone() }
    }));
    let catalog: Vec<ai::plan_edit::Entry> = pricing
        .catalog
        .iter()
        .filter(|c| {
            c.direction.is_none()
                && !have.iter().any(|i| i.catalog_id == Some(c.id))
                && !stops.iter().any(|s| s.id == c.id)
        })
        .map(|c| ai::plan_edit::Entry {
            id: c.id.to_string(),
            category: crate::routes::trips::category_of(&c.kind).into(),
            name: c.name.clone(),
        })
        .collect();
    let llm = state.llm_for(ctx.session.id).await;
    let out = ai::plan_edit::edit(llm.as_ref(), text, &entries, &catalog).await;
    state.log_llm(ctx.session.id, ai::plan_edit::ROUTE, llm.as_ref(), &out).await;
    if out.fallback_used {
        // LLM tắt: câu có tên một điểm đang trong lịch trình thì vẫn đưa thẻ đổi điểm.
        let said = fold(text);
        let named = stops.iter().find(|c| {
            let core = fold(c.name.split(" (").next().unwrap_or(&c.name));
            !core.is_empty() && said.contains(&core)
        });
        if let Some(c) = named {
            return Ok((true, sight_choices(state, ctx, fund_id, Some(c.id), None).await?));
        }
        return Ok((
            true,
            say("Mình chưa hiểu câu đổi lúc này. Thử: \u{201c}đổi vé xe\u{201d}, \u{201c}bỏ vé tham quan\u{201d}, \u{201c}thêm BBQ 1,5tr\u{201d}."),
        ));
    }

    // Bỏ một điểm tham quan (kể cả điểm miễn phí): đưa thẻ chọn điểm thay, kèm điểm câu đã nói nếu có (03/12).
    let sight_of = |id: &str| -> Option<Uuid> {
        let id = match id.strip_prefix("stop:") {
            Some(x) => x.parse().ok()?,
            None => have.iter().find(|i| i.id.to_string() == id)?.catalog_id?,
        };
        stops.iter().any(|c| c.id == id).then_some(id)
    };
    if let Some(from) = out.value.remove.iter().find_map(|r| sight_of(r)) {
        // Guard: điểm LLM chọn phải có ít nhất một từ trong câu người dùng ("lăng bác" ↔ "Lăng Chủ tịch…"); không thì
        // không đoán, cho chọn điểm muốn đổi trong lịch trình (thử 03/12: LLM chọn nhầm "Múa rối nước").
        let named = |id: Uuid| pricing.catalog.iter().find(|c| c.id == id).is_some_and(|c| shares_word(&c.name, text));
        let to = out.value.add.iter().find_map(|a| {
            let id: Uuid = a.catalog_id.as_deref()?.parse().ok()?;
            pricing.catalog.iter().any(|c| c.id == id && c.duration_min.is_some()).then_some(id)
        });
        let from = Some(from).filter(|id| named(*id));
        return Ok((false, sight_choices(state, ctx, fund_id, from, to.filter(|id| named(*id))).await?));
    }

    // Guard: chỉ giữ mã có trong đầu vào; số tiền phải có trong câu người dùng (TS §5 nguyên tắc 2).
    let said = guard::amounts_in(text);
    let remove: Vec<Uuid> =
        out.value.remove.iter().filter_map(|r| have.iter().find(|i| i.id.to_string() == *r).map(|i| i.id)).collect();
    let mut add = vec![];
    let mut missing = vec![];
    for a in &out.value.add {
        if let Some(c) = a.catalog_id.as_deref().and_then(|id| catalog.iter().find(|c| c.id == id)) {
            add.push(AddReq { catalog_id: c.id.parse().ok(), ..Default::default() });
            continue;
        }
        let category = a.category.as_str();
        let amount = a.amount.filter(|x| said.contains(x));
        if amount.is_none() && per_day_free(&pricing, &have, category).is_some() {
            add.push(AddReq { category: Some(category.into()), ..Default::default() });
        } else if amount.is_some() {
            add.push(AddReq { category: Some(category.into()), name: Some(a.name.clone()), amount, catalog_id: None });
        } else {
            missing.push(a.name.trim().to_string());
        }
    }
    // Bỏ vé đi lại mà không thêm gì thay: hỏi lại đổi sang xe / tàu / máy bay, đưa lịch chuyến để chọn.
    let drops_transport = remove.iter().any(|r| have.iter().any(|i| i.id == *r && i.category == "transport"));
    let adds_transport = add.iter().any(|a| {
        a.category.as_deref() == Some("transport")
            || a.catalog_id
                .is_some_and(|id| catalog_kind(&pricing, id).is_some_and(|k| matches!(k, "bus" | "flight" | "train")))
    });
    if drops_transport && !adds_transport {
        return Ok((false, transport_choices(state, ctx, fund_id, None).await?));
    }
    if let Some(first) = missing.first() {
        return Ok((
            false,
            say(format!(
                "Mình chưa có giá cho {}. Nhắn lại kèm số tiền ước tính cho cả nhóm, ví dụ \u{201c}thêm {first} 1,5tr\u{201d}.",
                missing.join(", ")
            )),
        ));
    }
    if remove.is_empty() && add.is_empty() {
        return Ok((
            false,
            say("Mình chưa thấy cần bỏ hay thêm hạng mục nào. Thử: \u{201c}bỏ vé tham quan\u{201d}, \u{201c}thêm BBQ 1,5tr\u{201d}."),
        ));
    }

    let adds = price_adds(&pricing, &have, &add, people, e.days)?;
    let pv = preview(&have, &remove, &adds, people, e.lock, ctx.session.now())?;
    let pv = active_preview(&mut *state.pool.acquire().await?, fund_id, &e, pv, ctx.session.now()).await?;
    let change = ChangeReq { remove, add };
    let id = Uuid::new_v4();
    let mut conn = state.pool.acquire().await?;
    store::sqlx::query(
        "INSERT INTO proposals (id, session_id, user_id, intent, payload) VALUES ($1,$2,$3,'edit_plan',$4)",
    )
    .bind(id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(json!({ "fund_id": fund_id, "change": change }))
    .execute(&mut *conn)
    .await?;
    let text = format!("Đổi kế hoạch: {} Bấm Xác nhận để mở phiếu cho cả nhóm.", summary(&pv, &adds));
    let added: Vec<Value> = adds.iter().map(|l| json!({ "name": l.1, "amount": l.3 })).collect();
    Ok((
        false,
        json!({ "type": "plan_edit", "text": text, "proposal_id": id, "fund_id": fund_id,
                "card": { "removed": pv.removed, "added": added, "old_total": pv.old_total, "total": pv.total,
                          "monthly_amount": pv.monthly, "months": pv.months } }),
    ))
}

/// Xác nhận proposal `edit_plan`: tính lại giá theo kế hoạch hiện tại rồi mở phiếu cho cả nhóm.
pub async fn execute(conn: &mut PgConnection, ctx: &Ctx, payload: &Value) -> ApiResult<Uuid> {
    let fund_id: Uuid = payload
        .get("fund_id")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
    let change: ChangeReq = serde_json::from_value(payload.get("change").cloned().unwrap_or_default())
        .map_err(|e| ApiError::Unprocessable(format!("payload proposal hỏng: {e}")))?;
    let e = editable(conn, ctx, fund_id, true).await?;
    let pricing = pricing_of(conn, &e).await?;
    let have = items(conn, fund_id).await?;
    let people = people(conn, fund_id).await?;
    let adds = price_adds(&pricing, &have, &change.add, people, e.days)?;
    let pv = preview(&have, &change.remove, &adds, people, e.lock, ctx.session.now())?;
    let pv = active_preview(conn, fund_id, &e, pv, ctx.session.now()).await?;
    if change.remove.is_empty() && adds.is_empty() {
        return Err(ApiError::BadRequest("không có gì để đổi".into()));
    }
    open_change(conn, ctx, fund_id, &summary(&pv, &adds), &change.remove, &adds, None).await?;
    Ok(fund_id)
}

/// Loại phương tiện đang có trong kế hoạch (theo dòng đi lại đặt được).
fn current_kind<'a>(p: &'a Pricing, have: &[Item]) -> Option<&'a str> {
    have.iter().filter(|i| i.category == "transport").find_map(|i| catalog_kind(p, i.catalog_id?))
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "flight" => "máy bay",
        "train" => "tàu",
        _ => "xe khách",
    }
}

/// Thẻ chọn vé khi nhắn đổi phương tiện: hỏi lại đổi sang loại nào (trừ loại đang đi), kèm lịch chuyến đi / về.
/// `wanted` = loại câu đã nói (vd. "đổi sang tàu"); trùng loại đang đi thì coi như chưa nói.
pub async fn transport_choices(state: &AppState, ctx: &Ctx, fund_id: Uuid, wanted: Option<&str>) -> ApiResult<Value> {
    let mut conn = state.pool.acquire().await?;
    let e = match editable(&mut conn, ctx, fund_id, false).await {
        Ok(e) => e,
        Err(ApiError::Conflict(m)) => return Ok(say(format!("Mình chưa đổi được: {m}."))),
        Err(err) => return Err(err),
    };
    let pricing = pricing_of(&mut conn, &e).await?;
    let have = items(&mut conn, fund_id).await?;
    let people = people(&mut conn, fund_id).await?;
    let current = current_kind(&pricing, &have);
    // 03/12: đi và về chọn loại riêng được, nên giữ cả loại đang đi (vd. giữ máy bay chiều đi, đổi chiều về sang tàu).
    let kinds = trips_by_kind(&pricing, None);
    if kinds.iter().all(|k| Some(k["kind"].as_str().unwrap_or("")) == current) {
        return Ok(say(format!("{} chưa có lịch chuyến loại khác để đổi.", e.destination)));
    }
    let wanted = wanted.filter(|w| Some(*w) != current && kinds.iter().any(|k| k["kind"] == *w));
    let names: Vec<&str> =
        kinds.iter().filter_map(|k| k["kind"].as_str()).filter(|k| Some(*k) != current).map(kind_label).collect();
    let now_label = current.map(kind_label).unwrap_or("phương tiện hiện tại");
    let text = match wanted {
        Some(w) => format!(
            "Đổi {now_label} sang {}: chọn chuyến đi và về bên dưới (mỗi chiều chọn loại riêng được), mình sẽ mở phiếu cho cả nhóm.",
            kind_label(w)
        ),
        None => format!(
            "Bạn muốn đổi {now_label} sang {}? Chọn chuyến đi và về bên dưới (mỗi chiều chọn loại riêng được), mình sẽ mở phiếu cho cả nhóm.",
            names.join(" hay ")
        ),
    };
    Ok(json!({ "type": "transport_change", "text": text, "fund_id": fund_id, "current": current,
               "wanted": wanted, "people": people, "kinds": kinds }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportReq {
    out_trip_id: Uuid,
    back_trip_id: Uuid,
}

/// `POST /trips/:fund_id/plan/transport {out_trip_id, back_trip_id}`: mở phiếu đổi vé đi lại cho cả nhóm. Phần đổi:
/// bỏ các dòng đi lại đang có, thêm hai chuyến đã chọn, lịch trình xếp lại theo giờ tới / giờ về mới.
pub async fn transport(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<TransportReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let e = editable(&mut tx, &ctx, fund_id, true).await?;
    let pricing = pricing_of(&mut tx, &e).await?;
    let have = items(&mut tx, fund_id).await?;
    let people = people(&mut tx, fund_id).await?;
    let (bought,): (i64,) = store::sqlx::query_as(
        "SELECT COUNT(*) FROM plan_items WHERE fund_id = $1 AND category = 'transport' AND status = 'purchased'",
    )
    .bind(fund_id)
    .fetch_one(&mut *tx)
    .await?;
    if bought > 0 {
        return Err(ApiError::Conflict("vé đi lại đã mua, không đổi được"));
    }
    let remove: Vec<Uuid> = have.iter().filter(|i| i.category == "transport").map(|i| i.id).collect();
    let (adds, plan_days, dropped) = retime(&pricing, &e.plan_days, e.days, people, req.out_trip_id, req.back_trip_id)?;
    let pv = preview(&have, &remove, &adds, people, e.lock, ctx.session.now())?;
    let pv = active_preview(&mut tx, fund_id, &e, pv, ctx.session.now()).await?;
    let mut text = summary(&pv, &adds);
    if !dropped.is_empty() {
        text.push_str(&format!(" Giờ mới không còn chỗ trong lịch cho: {}.", dropped.join(", ")));
    }
    let reply = open_change(&mut tx, &ctx, fund_id, &text, &remove, &adds, Some(Value::Array(plan_days))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "intent": "edit_plan", "fallback": false, "reply": reply })))
}

/// Các từ (không dấu, ≥ 3 chữ) của một chuỗi.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).map(fold).filter(|w| w.len() >= 3).collect()
}

/// Tên điểm (bỏ phần trong ngoặc) và câu người dùng có chung ít nhất một từ.
fn shares_word(name: &str, text: &str) -> bool {
    let said = words(text);
    words(name.split(" (").next().unwrap_or(name)).iter().any(|w| said.contains(w))
}

/// Cặp chuyến đi / về đang có trong kế hoạch (để xếp lại lịch theo giờ vé).
fn trip_pair(p: &Pricing, have: &[Item]) -> Option<(Uuid, Uuid)> {
    let leg = |dir: &str| {
        have.iter()
            .filter_map(|i| i.catalog_id)
            .find(|id| p.catalog.iter().any(|c| c.id == *id && c.direction.as_deref() == Some(dir)))
    };
    leg("out").zip(leg("back"))
}

/// Thẻ đổi điểm tham quan (quyết định 03/12): điểm muốn đổi (`from`; chưa rõ thì cho chọn trong lịch trình) và các
/// điểm chưa có trong lịch trình để thay (ảnh, giá vé, thời gian); `to` = điểm câu đã nói nếu có.
pub async fn sight_choices(
    state: &AppState,
    ctx: &Ctx,
    fund_id: Uuid,
    from: Option<Uuid>,
    to: Option<Uuid>,
) -> ApiResult<Value> {
    let mut conn = state.pool.acquire().await?;
    let e = match editable(&mut conn, ctx, fund_id, false).await {
        Ok(e) => e,
        Err(ApiError::Conflict(m)) => return Ok(say(format!("Mình chưa đổi được: {m}."))),
        Err(err) => return Err(err),
    };
    let pricing = pricing_of(&mut conn, &e).await?;
    let stops = plan_stops(&pricing, &e.plan_days);
    let mut options: Vec<_> =
        pricing.catalog.iter().filter(|c| c.duration_min.is_some() && !stops.iter().any(|s| s.id == c.id)).collect();
    if options.is_empty() {
        return Ok(say(format!("{} không còn điểm nào khác ngoài lịch trình để đổi.", e.destination)));
    }
    options.sort_by(|a, b| a.area.cmp(&b.area).then(b.price.cmp(&a.price)));
    let from = from.and_then(|id| stops.iter().find(|c| c.id == id).copied());
    let to = to.filter(|id| options.iter().any(|c| c.id == *id));
    let text = match from {
        Some(c) => format!("Đổi {} sang điểm nào? Chọn bên dưới, mình mở phiếu cho cả nhóm.", c.name),
        None => "Bạn muốn đổi điểm nào trong lịch trình? Chọn điểm cũ và điểm mới, mình mở phiếu cho cả nhóm.".into(),
    };
    Ok(json!({ "type": "sight_change", "text": text, "fund_id": fund_id, "destination": e.destination,
               "from_id": from.map(|c| c.id), "to_id": to,
               "stops": stops.iter().map(|c| sight_json(c)).collect::<Vec<_>>(),
               "options": options.iter().map(|c| sight_json(c)).collect::<Vec<_>>() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SightOptionsReq {
    #[serde(default)]
    from_id: Option<Uuid>,
}

/// `POST /trips/:fund_id/plan/sight-options {from_id?}`: nút "Đổi điểm này" trên lịch trình, mở cùng thẻ như chat.
pub async fn sight_options(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<SightOptionsReq>,
) -> ApiResult<Json<Value>> {
    Ok(Json(sight_choices(&state, &ctx, fund_id, req.from_id, None).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SightReq {
    from_id: Uuid,
    to_id: Uuid,
}

/// `POST /trips/:fund_id/plan/sight {from_id, to_id}`: mở phiếu đổi điểm cho cả nhóm. Phần đổi: bỏ dòng vé của điểm cũ
/// (nếu có), thêm dòng vé điểm mới (nếu có giá), lịch trình xếp lại với điểm mới ở chỗ điểm cũ.
pub async fn sight(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<SightReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let e = editable(&mut tx, &ctx, fund_id, true).await?;
    let pricing = pricing_of(&mut tx, &e).await?;
    let have = items(&mut tx, fund_id).await?;
    let people = people(&mut tx, fund_id).await?;
    let stops = plan_stops(&pricing, &e.plan_days);
    let from = stops
        .iter()
        .find(|c| c.id == req.from_id)
        .copied()
        .ok_or(ApiError::Conflict("điểm cần đổi không còn trong lịch trình"))?;
    if stops.iter().any(|c| c.id == req.to_id) {
        return Err(ApiError::Conflict("điểm mới đã có trong lịch trình"));
    }
    let (bought,): (i64,) = store::sqlx::query_as(
        "SELECT COUNT(*) FROM plan_items WHERE fund_id = $1 AND catalog_id = $2 AND status = 'purchased'",
    )
    .bind(fund_id)
    .bind(from.id)
    .fetch_one(&mut *tx)
    .await?;
    if bought > 0 {
        return Err(ApiError::Conflict("vé điểm này đã mua, không đổi được"));
    }
    let (plan_days, dropped) =
        swap_sight(&pricing, &e.plan_days, e.days, trip_pair(&pricing, &have), from.id, req.to_id)?;
    let to = pricing
        .catalog
        .iter()
        .find(|c| c.id == req.to_id)
        .ok_or(ApiError::BadRequest("điểm mới không có trong danh sách".into()))?;
    let remove: Vec<Uuid> = have.iter().filter(|i| i.catalog_id == Some(from.id)).map(|i| i.id).collect();
    let amount = plan::line_cost(&to.kind, to.price, people, e.days);
    let adds: Vec<NewLine> =
        if amount > 0 { vec![("activity".into(), to.name.clone(), Some(to.id), amount)] } else { vec![] };
    let pv = preview(&have, &remove, &adds, people, e.lock, ctx.session.now())?;
    let pv = active_preview(&mut tx, fund_id, &e, pv, ctx.session.now()).await?;
    let mut text = format!("đổi {} sang {}. {}", from.name, to.name, money(&pv));
    if !dropped.is_empty() {
        text.push_str(&format!(" Lịch không còn chỗ cho: {}.", dropped.join(", ")));
    }
    let reply = open_change(&mut tx, &ctx, fund_id, &text, &remove, &adds, Some(Value::Array(plan_days))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "intent": "edit_plan", "fallback": false, "reply": reply })))
}

#[cfg(test)]
mod tests {
    use super::shares_word;

    #[test]
    fn sight_named_in_text_by_a_shared_word() {
        assert!(shares_word("Lăng Chủ tịch Hồ Chí Minh", "mọi người không thích lăng bác, đổi chỗ khác"));
        assert!(!shares_word("Múa rối nước Thăng Long", "mọi người không thích lăng bác, đổi chỗ khác"));
        assert!(shares_word("Bảo tàng Dân tộc học Việt Nam", "bỏ cái bảo tàng đi"));
        assert!(!shares_word("Bà Nà Hills (cáp treo khứ hồi)", "đổi cáp treo"));
    }
}
