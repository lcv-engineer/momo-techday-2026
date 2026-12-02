//! Sửa kế hoạch chuyến đi (TS §5 `plan.edit`, quyết định 02/12): chỉ chủ kèo, chỉ khi nhóm đang vote kế hoạch.
//! Sửa xong tính lại dự toán và mức góp, xóa phiếu cũ, cả nhóm vote lại 24 giờ. Lịch trình theo ngày giữ nguyên.
//! - Nhắn câu (màn kế hoạch hoặc khung agent) → `plan.edit` đề xuất → thẻ xác nhận (proposal `edit_plan`).
//! - Sửa tay trên màn kế hoạch → áp ngay (bấm nút đã là xác nhận).
//!
//! Giá do code tính: hạng mục trong danh mục theo giá seed, ăn uống theo giá ước tính mỗi người mỗi ngày;
//! hạng mục ngoài danh mục phải có số tiền do người dùng ghi (bằng câu thì số đó phải có trong câu).

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use domain::{guard, plan};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::trips::{category_label, load_pricing, Pricing, BUFFER_PCT, DEFAULT_ORIGIN, FUND_CAP, VOTE_HOURS},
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

/// Chuyến đi đang sửa được: quỹ nháp, vote kế hoạch mới nhất còn mở, người gọi là chủ kèo.
pub struct Editable {
    destination: String,
    days: u32,
    lock: DateTime<Utc>,
    vote_id: Uuid,
}

/// `lock = true` khóa dòng quỹ để hai lần sửa không chồng nhau.
pub async fn editable(conn: &mut PgConnection, ctx: &Ctx, fund_id: Uuid, lock: bool) -> ApiResult<Editable> {
    type Row = (Uuid, String, String, i32, DateTime<Utc>, Option<Uuid>, Option<String>);
    let sql = format!(
        "SELECT f.owner_id, f.status, COALESCE(t.destination, ''), t.days, f.deadline_sim, v.id, v.status
           FROM funds f JOIN trips t ON t.fund_id = f.id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3 AND m.left_at IS NULL
           LEFT JOIN LATERAL (SELECT id, status FROM votes WHERE fund_id = f.id AND subject = 'plan'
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
    let (owner, status, destination, days, lock, vote_id, vote_status) =
        row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::Conflict("chỉ chủ kèo sửa được kế hoạch"));
    }
    match (status.as_str(), vote_id, vote_status.as_deref()) {
        ("draft", Some(vote_id), Some("open")) => Ok(Editable { destination, days: days as u32, lock, vote_id }),
        _ => Err(ApiError::Conflict("chỉ sửa được kế hoạch khi nhóm đang vote kế hoạch")),
    }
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
    let months = store::collect_dates(now, lock).len() as u32;
    let monthly = plan::monthly_amount(total, people, months)
        .ok_or(ApiError::Unprocessable("đã qua hạn chốt, không còn kỳ góp nào".into()))?;
    let removed = have.iter().filter(|i| remove.contains(&i.id)).map(|i| i.name.clone()).collect();
    Ok(Preview { removed, total, old_total, monthly, months })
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
    format!(
        "{}. Dự toán {} → {} (ước tính), mỗi người góp {}/tháng trong {} tháng.",
        parts.join("; "),
        fmt_vnd(pv.old_total),
        fmt_vnd(pv.total),
        fmt_vnd(pv.monthly),
        pv.months
    )
}

/// Áp thay đổi: thay hạng mục, tính lại dự phòng + mức góp, xóa phiếu cũ và mở lại vote 24 giờ.
pub async fn apply(conn: &mut PgConnection, ctx: &Ctx, fund_id: Uuid, req: &ChangeReq) -> ApiResult<Value> {
    let e = editable(conn, ctx, fund_id, true).await?;
    let pricing = load_pricing(conn, &e.destination, DEFAULT_ORIGIN)
        .await?
        .ok_or(ApiError::NotFound("chưa có giá cho điểm đến này"))?;
    let have = items(conn, fund_id).await?;
    let people = people(conn, fund_id).await?;
    let adds = price_adds(&pricing, &have, &req.add, people, e.days)?;
    let now = ctx.session.now();
    let pv = preview(&have, &req.remove, &adds, people, e.lock, now)?;
    if req.remove.is_empty() && adds.is_empty() {
        return Err(ApiError::BadRequest("không có gì để sửa".into()));
    }

    store::sqlx::query("DELETE FROM plan_items WHERE fund_id = $1 AND (id = ANY($2) OR category = 'buffer')")
        .bind(fund_id)
        .bind(&req.remove)
        .execute(&mut *conn)
        .await?;
    let kept: i64 = have.iter().filter(|i| !req.remove.contains(&i.id)).map(|i| i.amount).sum();
    let buffer = pv.total - kept - adds.iter().map(|l| l.3).sum::<i64>();
    let buffer_line = (buffer > 0).then(|| ("buffer".to_string(), format!("Dự phòng {BUFFER_PCT}%"), None, buffer));
    for (category, name, catalog_id, amount) in adds.iter().chain(buffer_line.iter()) {
        store::sqlx::query(
            "INSERT INTO plan_items (id, fund_id, category, name, est_amount, catalog_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(category)
        .bind(name)
        .bind(amount)
        .bind(catalog_id)
        .execute(&mut *conn)
        .await?;
    }
    store::sqlx::query("UPDATE trips SET monthly_amount = $2 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(pv.monthly)
        .execute(&mut *conn)
        .await?;

    // Kế hoạch đã khác cái mọi người bầu: xóa phiếu, gia hạn và hẹn đóng lại. Việc đóng cũ chạy trước hạn mới
    // chỉ đếm lại phiếu (lúc đó chưa đủ) nên không đóng nhầm.
    let closes = now + Duration::hours(VOTE_HOURS);
    store::sqlx::query("DELETE FROM ballots WHERE vote_id = $1").bind(e.vote_id).execute(&mut *conn).await?;
    store::sqlx::query("UPDATE votes SET closes_at_sim = $2 WHERE id = $1")
        .bind(e.vote_id)
        .bind(closes)
        .execute(&mut *conn)
        .await?;
    store::schedule_job(conn, ctx.session.id, Some(fund_id), "vote_close", closes, json!({ "vote_id": e.vote_id }))
        .await?;
    // Phiếu dự phòng đang mở ghi số theo dự toán cũ: tính lại từng mức và xóa phiếu đã bầu (gộp 02/12).
    store::refresh_buffer_vote(conn, fund_id).await?;
    let text = format!("Chủ kèo đã sửa kế hoạch: {} Phiếu cũ đã xóa, cả nhóm vote lại nhé!", summary(&pv, &adds));
    let card =
        json!({ "type": "vote", "vote_id": e.vote_id, "subject": "plan", "closes_at_sim": closes, "options": null });
    store::post_message(
        conn,
        NewMessage {
            session_id: ctx.session.id,
            fund_id,
            to_user: None,
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: now,
        },
    )
    .await?;
    Ok(
        json!({ "fund_id": fund_id, "vote_id": e.vote_id, "total": pv.total, "monthly_amount": pv.monthly, "months": pv.months }),
    )
}

/// `POST /trips/:fund_id/plan/change {remove[], add[]}`: sửa tay trên màn kế hoạch, áp ngay.
pub async fn change(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<ChangeReq>,
) -> ApiResult<Json<Value>> {
    if req.remove.len() + req.add.len() > 20 {
        return Err(ApiError::BadRequest("sửa tối đa 20 hạng mục một lần".into()));
    }
    let mut tx = state.pool.begin().await?;
    let out = apply(&mut tx, &ctx, fund_id, &req).await?;
    tx.commit().await?;
    Ok(Json(out))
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

/// Câu sửa kế hoạch → thẻ xác nhận (proposal `edit_plan`), hoặc câu hỏi lại. Trả (LLM lỗi?, câu trả lời).
/// Không phải chủ kèo / không còn vote thì trả lời bằng câu, không gọi LLM.
pub async fn from_text(state: &AppState, ctx: &Ctx, fund_id: Uuid, text: &str) -> ApiResult<(bool, Value)> {
    let mut conn = state.pool.acquire().await?;
    let e = match editable(&mut conn, ctx, fund_id, false).await {
        Ok(e) => e,
        Err(ApiError::Conflict(m)) => return Ok((false, say(format!("Mình chưa sửa được: {m}.")))),
        Err(err) => return Err(err),
    };
    let pricing = load_pricing(&mut conn, &e.destination, DEFAULT_ORIGIN)
        .await?
        .ok_or(ApiError::NotFound("chưa có giá cho điểm đến này"))?;
    let have = items(&mut conn, fund_id).await?;
    let people = people(&mut conn, fund_id).await?;
    drop(conn);

    let entries: Vec<ai::plan_edit::Entry> = have
        .iter()
        .map(|i| ai::plan_edit::Entry { id: i.id.to_string(), category: i.category.clone(), name: i.name.clone() })
        .collect();
    let catalog: Vec<ai::plan_edit::Entry> = pricing
        .catalog
        .iter()
        .filter(|c| c.direction.is_none() && !have.iter().any(|i| i.catalog_id == Some(c.id)))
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
        return Ok((
            true,
            say("Mình chưa sửa được bằng câu lúc này. Bạn bỏ hoặc thêm hạng mục ngay trên màn kế hoạch nhé."),
        ));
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
    let text = format!("Sửa kế hoạch: {} Bấm Xác nhận để áp, cả nhóm sẽ vote lại.", summary(&pv, &adds));
    let added: Vec<Value> = adds.iter().map(|l| json!({ "name": l.1, "amount": l.3 })).collect();
    Ok((
        false,
        json!({ "type": "plan_edit", "text": text, "proposal_id": id, "fund_id": fund_id,
                "card": { "removed": pv.removed, "added": added, "old_total": pv.old_total, "total": pv.total,
                          "monthly_amount": pv.monthly, "months": pv.months } }),
    ))
}

/// Xác nhận proposal `edit_plan`.
pub async fn execute(conn: &mut PgConnection, ctx: &Ctx, payload: &Value) -> ApiResult<Uuid> {
    let fund_id: Uuid = payload
        .get("fund_id")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
    let change: ChangeReq = serde_json::from_value(payload.get("change").cloned().unwrap_or_default())
        .map_err(|e| ApiError::Unprocessable(format!("payload proposal hỏng: {e}")))?;
    apply(conn, ctx, fund_id, &change).await?;
    Ok(fund_id)
}

/// Hạng mục chủ kèo thêm tay được: dịch vụ danh mục chưa có trong kế hoạch, và ăn uống ước tính nếu đã bỏ.
pub async fn addable(conn: &mut PgConnection, fund_id: Uuid, e: &Editable) -> ApiResult<Vec<Value>> {
    let pricing = load_pricing(conn, &e.destination, DEFAULT_ORIGIN)
        .await?
        .ok_or(ApiError::NotFound("chưa có giá cho điểm đến này"))?;
    let have = items(conn, fund_id).await?;
    let people = people(conn, fund_id).await?;
    let mut out: Vec<Value> = pricing
        .catalog
        .iter()
        .filter(|c| c.direction.is_none() && !have.iter().any(|i| i.catalog_id == Some(c.id)))
        .map(|c| json!({ "catalog_id": c.id, "name": c.name, "est_amount": plan::line_cost(&c.kind, c.price, people, e.days) }))
        .collect();
    for (category, per_day) in &pricing.per_day {
        if per_day_free(&pricing, &have, category).is_some() {
            out.push(json!({ "category": category, "name": category_label(category, e.days),
                             "est_amount": plan::per_day_cost(*per_day, people, e.days) }));
        }
    }
    Ok(out)
}
