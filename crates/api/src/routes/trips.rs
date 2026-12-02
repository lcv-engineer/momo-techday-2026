//! Quỹ du lịch (BL §7): lên kèo → kế hoạch + dự toán → cả nhóm vote → chủ quỹ xác nhận lập quỹ → góp hằng tháng.
//!
//! Mọi con số do code tính từ seed (`migrations/0004_seed_dalat.sql`) và `domain::plan`. Planner chỉ chọn hạng mục.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Duration, Months, Utc};
use domain::{plan, Amount};
use serde::Deserialize;
use serde_json::{json, Value};
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::{
        access::{insert_fund, NewFund},
        proposals::session_people,
    },
    state::AppState,
};

/// Mặc định BL ⚙: dự phòng 10% (§7.4), chốt tiền 14 ngày trước ngày đi (§7.1), vote 24h (§6.5).
pub(crate) const BUFFER_PCT: u32 = 10;
const LOCK_DAYS: i64 = 14;
pub(crate) const VOTE_HOURS: i64 = 24;
/// Trần mỗi quỹ (TS §12, mặc định 25 triệu): chỉ cảnh báo.
pub(crate) const FUND_CAP: i64 = 25_000_000;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct KickoffForm {
    pub destination: String,
    #[serde(default)]
    pub origin: Option<String>,
    pub days: u32,
    /// Budget mỗi người, hoặc `budget_total` cho cả nhóm (code chia theo số người đi). Đúng một trong hai.
    #[serde(default)]
    pub budget_per_person: Option<Amount>,
    #[serde(default)]
    pub budget_total: Option<Amount>,
    pub depart_in_months: u32,
    #[serde(default)]
    pub split_mode: Option<String>,
    /// Người đi chuyến này; rỗng = cả nhóm. Người lên kèo luôn đi.
    #[serde(default)]
    pub member_ids: Vec<Uuid>,
    /// "Chuyến sau đi đâu?": quỹ đã tất toán của cùng nhóm, chuyển phần tiền giữ lại sang quỹ mới.
    #[serde(default)]
    pub carry_from: Option<Uuid>,
}

/// `POST /trips`: form lên kèo thủ công (cũng là đường dự phòng khi Router lỗi).
pub async fn create(State(state): State<AppState>, ctx: Ctx, Json(f): Json<KickoffForm>) -> ApiResult<Json<Value>> {
    Ok(Json(kickoff(&state, &ctx, f).await?))
}

/// Một dòng danh mục seed (`service_catalog`).
pub(crate) struct CatalogRow {
    pub(crate) id: Uuid,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) price: i64,
    destination: String,
}

/// Giá seed của một điểm đến: danh mục đặt được và giá ước tính theo người theo ngày.
pub(crate) struct Pricing {
    destination: String,
    pub(crate) catalog: Vec<CatalogRow>,
    pub(crate) per_day: Vec<(String, i64)>,
}

/// Một dòng dự toán.
struct Line {
    category: String,
    name: String,
    catalog_id: Option<Uuid>,
    amount: i64,
}

pub(crate) async fn load_pricing(conn: &mut PgConnection, destination: &str) -> ApiResult<Pricing> {
    let rows: Vec<(Uuid, String, String, i64, String)> = store::sqlx::query_as(
        "SELECT id, kind, name, price, destination FROM service_catalog WHERE lower(destination) = lower($1) ORDER BY name",
    )
    .bind(destination)
    .fetch_all(&mut *conn)
    .await?;
    let catalog: Vec<CatalogRow> = rows
        .into_iter()
        .map(|(id, kind, name, price, destination)| CatalogRow { id, kind, name, price, destination })
        .collect();
    let per_day: Vec<(String, i64)> = store::sqlx::query_as(
        "SELECT category, per_person_per_day FROM price_estimates WHERE lower(destination) = lower($1) ORDER BY category",
    )
    .bind(destination)
    .fetch_all(&mut *conn)
    .await?;
    let Some(canonical) = catalog.first().map(|c| c.destination.clone()) else {
        return Err(ApiError::Unprocessable(format!("chưa có dữ liệu giá cho {destination}")));
    };
    Ok(Pricing { destination: canonical, catalog, per_day })
}

pub(crate) fn category_of(kind: &str) -> &'static str {
    match kind {
        "stay" => "stay",
        "ticket" => "activity",
        _ => "transport",
    }
}

pub(crate) fn category_label(category: &str, days: u32) -> String {
    match category {
        "food" => format!("Ăn uống {days} ngày"),
        "transport" => "Đi lại".into(),
        "stay" => "Chỗ ở".into(),
        _ => "Vui chơi".into(),
    }
}

/// Dòng dự toán: hạng mục Planner chọn (id lạ bị bỏ; không chọn được gì thì lấy cả danh mục),
/// rồi giá ước tính theo ngày cho hạng mục nào danh mục chưa có.
fn price_lines(p: &Pricing, picked_ids: &[String], people: u32, days: u32) -> Vec<Line> {
    let mut picked: Vec<&CatalogRow> = p.catalog.iter().filter(|c| picked_ids.contains(&c.id.to_string())).collect();
    if picked.is_empty() {
        picked = p.catalog.iter().collect();
    }
    let mut lines: Vec<Line> = picked
        .iter()
        .map(|c| Line {
            category: category_of(&c.kind).into(),
            name: c.name.clone(),
            catalog_id: Some(c.id),
            amount: plan::line_cost(&c.kind, c.price, people, days),
        })
        .collect();
    for (category, per_day) in &p.per_day {
        if !lines.iter().any(|l| &l.category == category) {
            lines.push(Line {
                category: category.clone(),
                name: category_label(category, days),
                catalog_id: None,
                amount: plan::per_day_cost(*per_day, people, days),
            });
        }
    }
    lines
}

/// Tên chuẩn trong danh mục seed của điểm người dùng gõ, so không dấu, không hoa, bỏ khoảng trắng
/// ("Da Lat", "dalat" → "Đà Lạt"). `None` khi chưa có giá cho điểm đó.
pub async fn find_destination(conn: &mut PgConnection, said: &str) -> ApiResult<Option<String>> {
    let names: Vec<(String,)> =
        store::sqlx::query_as("SELECT DISTINCT destination FROM service_catalog").fetch_all(&mut *conn).await?;
    let key = fold(said);
    Ok(names.into_iter().map(|(n,)| n).find(|n| fold(n) == key))
}

/// Bỏ dấu tiếng Việt, chữ thường, chỉ giữ chữ và số.
fn fold(s: &str) -> String {
    const FROM: &str = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ";
    const TO: &str = "aaaaaaaaaaaaaaaaaeeeeeeeeeeeiiiiiooooooooooooooooouuuuuuuuuuuyyyyyd";
    s.to_lowercase()
        .chars()
        .map(|c| FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c))
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn fold_ignores_accents_case_and_spaces() {
        assert_eq!(super::fold("Đà Lạt"), "dalat");
        assert_eq!(super::fold("da lat"), "dalat");
        assert_eq!(super::fold("Vũng Tàu"), "vungtau");
        assert_eq!(super::fold("PHAN THIẾT"), "phanthiet");
    }
}

/// Gợi ý điểm đến khi câu lên kèo chưa có (BL §7.4): mọi điểm có giá seed, kèm dự toán mỗi người (gồm dự phòng,
/// cả danh mục, không gọi Planner) cho từng số ngày. Lọc "vừa budget" ở thẻ xác nhận vì budget cho ai chọn ở đó.
pub async fn destination_estimates(conn: &mut PgConnection, people: u32, days: &[u32]) -> ApiResult<Vec<Value>> {
    let names: Vec<(String,)> =
        store::sqlx::query_as("SELECT DISTINCT destination FROM service_catalog ORDER BY destination")
            .fetch_all(&mut *conn)
            .await?;
    let people = people.max(1);
    let mut out = vec![];
    for (name,) in names {
        let p = load_pricing(conn, &name).await?;
        let estimates: Vec<Value> = days
            .iter()
            .map(|&d| {
                let items: Vec<i64> = price_lines(&p, &[], people, d).iter().map(|l| l.amount).collect();
                let n = i64::from(people);
                let per_person = (plan::estimate(&items, BUFFER_PCT) + n - 1) / n;
                json!({ "days": d, "per_person": per_person })
            })
            .collect();
        out.push(json!({ "destination": p.destination, "estimates": estimates }));
    }
    Ok(out)
}

/// Lên kèo: dựng kế hoạch, dự toán, quỹ nháp và mở vote kế hoạch. Không đụng tới tiền.
pub async fn kickoff(state: &AppState, ctx: &Ctx, f: KickoffForm) -> ApiResult<Value> {
    if !(1..=14).contains(&f.days) {
        return Err(ApiError::BadRequest("số ngày phải trong khoảng 1..14".into()));
    }
    if !(1..=12).contains(&f.depart_in_months) {
        return Err(ApiError::BadRequest("đi sau 1..12 tháng".into()));
    }
    let split_mode = match f.split_mode.as_deref() {
        None | Some("equal") => "equal",
        Some("items") => "items",
        Some(_) => return Err(ApiError::BadRequest("split_mode là equal hoặc items".into())),
    };
    let origin: String = f.origin.unwrap_or_default().trim().chars().take(100).collect();

    let mut conn = state.pool.acquire().await?;
    let group = session_people(&mut conn, ctx.session.id).await?;
    let members = if f.member_ids.is_empty() {
        group
    } else {
        let mut m = f.member_ids.clone();
        if !m.contains(&ctx.user.0) {
            m.push(ctx.user.0);
        }
        m.sort();
        m.dedup();
        if m.iter().any(|u| !group.contains(u)) {
            return Err(ApiError::BadRequest("có người đi không thuộc nhóm".into()));
        }
        m
    };
    let people = members.len() as u32;
    let budget_per_person = match (f.budget_per_person, f.budget_total) {
        (Some(b), None) => b,
        (None, Some(t)) => Amount::new(t.vnd() / i64::from(people.max(1)))?,
        _ => return Err(ApiError::BadRequest("cần đúng một trong budget_per_person hoặc budget_total".into())),
    };
    let pricing = load_pricing(&mut conn, f.destination.trim()).await?;
    drop(conn);

    let entries: Vec<ai::planner::CatalogEntry> = pricing
        .catalog
        .iter()
        .map(|c| ai::planner::CatalogEntry { id: c.id.to_string(), kind: c.kind.clone(), name: c.name.clone() })
        .collect();
    let llm = state.llm_for(ctx.session.id).await;
    let out =
        ai::planner::plan(llm.as_ref(), &pricing.destination, people, f.days, budget_per_person.vnd(), &entries).await;
    state.log_llm(ctx.session.id, ai::planner::ROUTE, llm.as_ref(), &out).await;

    let mut lines = price_lines(&pricing, &out.value.catalog_ids, people, f.days);
    let subtotal: Vec<i64> = lines.iter().map(|l| l.amount).collect();
    let total = plan::estimate(&subtotal, BUFFER_PCT);
    let buffer = total - subtotal.iter().sum::<i64>();
    if buffer > 0 {
        lines.push(Line {
            category: "buffer".into(),
            name: format!("Dự phòng {BUFFER_PCT}%"),
            catalog_id: None,
            amount: buffer,
        });
    }

    let now = ctx.session.now();
    let depart = now
        .checked_add_months(Months::new(f.depart_in_months))
        .ok_or(ApiError::BadRequest("ngày đi không hợp lệ".into()))?;
    let lock = depart - Duration::days(LOCK_DAYS);
    let dates = store::collect_dates(now, lock);
    let Some(first_due) = dates.first().copied() else {
        return Err(ApiError::Unprocessable("ngày đi quá gần, không còn kỳ góp nào trước hạn chốt".into()));
    };
    let months = dates.len() as u32;
    let monthly =
        plan::monthly_amount(total, people, months).ok_or(ApiError::Unprocessable("nhóm không có ai".into()))?;
    let destination = pricing.destination;
    let plan_days = serde_json::to_value(&out.value.days).expect("plan serializes");

    let mut tx = state.pool.begin().await?;
    let title = format!("Đi {destination}");
    let fund_id = insert_fund(
        &mut tx,
        ctx,
        NewFund {
            kind: "trip",
            title: &title,
            occasion: "happy",
            split_mode,
            // Quỹ du lịch bật minh bạch sẵn (quyết định 30/11): mua vượt ngưỡng phải vote.
            transparent: true,
            status: "draft",
            deadline_sim: lock,
            honoree_id: None,
            members: &members,
        },
    )
    .await?;
    store::sqlx::query(
        "INSERT INTO trips (fund_id, phase, origin, destination, people, days, budget_per_person, depart_sim,
                            collect_day, monthly_amount, lock_days, buffer_pct, plan)
         VALUES ($1,'planning',$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
    )
    .bind(fund_id)
    .bind(&origin)
    .bind(&destination)
    .bind(people as i32)
    .bind(f.days as i32)
    .bind(budget_per_person.vnd())
    .bind(depart)
    .bind(store::COLLECT_DAY as i32)
    .bind(monthly)
    .bind(LOCK_DAYS as i32)
    .bind(BUFFER_PCT as i32)
    .bind(&plan_days)
    .execute(&mut *tx)
    .await?;
    for l in &lines {
        store::sqlx::query(
            "INSERT INTO plan_items (id, fund_id, category, name, est_amount, catalog_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(&l.category)
        .bind(&l.name)
        .bind(l.amount)
        .bind(l.catalog_id)
        .execute(&mut *tx)
        .await?;
    }
    let question = format!(
        "Kế hoạch {destination} {} ngày: dự toán {} (ước tính), mỗi người góp {}/tháng trong {months} tháng. Cả nhóm vote nhé!",
        f.days,
        fmt_vnd(total),
        fmt_vnd(monthly)
    );
    let closes = now + Duration::hours(VOTE_HOURS);
    let vote_id =
        store::open_vote(&mut tx, ctx.session.id, fund_id, "plan", Some(fund_id), ctx.user.0, &question, closes, now)
            .await?;
    let carried = match f.carry_from {
        Some(old) => {
            // Quỹ cũ phải cùng sandbox; `carry_into` kiểm chủ quỹ, đã tất toán, chưa chuyển.
            let same: Option<(i32,)> = store::sqlx::query_as("SELECT 1 FROM funds WHERE id = $1 AND session_id = $2")
                .bind(old)
                .bind(ctx.session.id)
                .fetch_optional(&mut *tx)
                .await?;
            same.ok_or(ApiError::NotFound("không tìm thấy chuyến trước"))?;
            store::carry_into(&mut tx, old, fund_id, ctx.user.0, now).await?
        }
        None => 0,
    };
    tx.commit().await?;

    let items: Vec<Value> = lines
        .iter()
        .map(|l| json!({ "category": l.category, "name": l.name, "est_amount": l.amount, "bookable": l.catalog_id.is_some() }))
        .collect();
    Ok(json!({
        "fund_id": fund_id,
        "vote_id": vote_id,
        "carried": carried,
        "card": {
            "type": "trip_plan", "destination": destination, "origin": origin, "people": people, "days": f.days,
            "plan_days": plan_days, "items": items, "total": total, "monthly_amount": monthly, "months": months,
            "depart_sim": depart, "lock_sim": lock, "first_due_sim": first_due,
            "over_budget": total > budget_per_person.vnd() * i64::from(people), "over_cap": total > FUND_CAP,
            "estimated": true, "plan_fallback": out.fallback_used,
        }
    }))
}

type TripRow = (String, String, Uuid, String, i32, DateTime<Utc>, DateTime<Utc>);

/// Xác nhận proposal `create_trip_fund`: quỹ nháp → đang góp, mở kỳ góp đầu, điền giao kèo từ thông tin quỹ.
pub async fn execute_create_trip_fund(conn: &mut PgConnection, ctx: &Ctx, payload: &Value) -> ApiResult<Uuid> {
    let fund_id: Uuid = payload
        .get("fund_id")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
    let row: Option<TripRow> = store::sqlx::query_as(
        "SELECT f.status, f.title, f.owner_id, t.destination, t.days, t.depart_sim, f.deadline_sim
           FROM funds f JOIN trips t ON t.fund_id = f.id
          WHERE f.id = $1 AND f.session_id = $2 AND f.kind = 'trip' FOR UPDATE OF f",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    let (status, title, owner, destination, _days, depart, lock) =
        row.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy quỹ"));
    }
    if status != "draft" {
        return Err(ApiError::Conflict("quỹ đã được lập"));
    }
    let now = ctx.session.now();
    let dates = store::collect_dates(now, lock);
    if dates.is_empty() {
        return Err(ApiError::Unprocessable("đã qua hạn chốt, không còn kỳ góp nào".into()));
    }
    let (total,): (i64,) = store::sqlx::query_as(
        "SELECT COALESCE(SUM(est_amount), 0)::BIGINT FROM plan_items WHERE fund_id = $1 AND status <> 'cancelled'",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let (people,): (i64,) =
        store::sqlx::query_as("SELECT COUNT(*) FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    let months = dates.len() as u32;
    let monthly =
        plan::monthly_amount(total, people as u32, months).ok_or(ApiError::Unprocessable("quỹ không có ai".into()))?;

    // Giao kèo (BL §7.3): code điền từ thông tin quỹ, không do LLM viết.
    let pact = json!({
        "monthly_amount": monthly, "collect_day": store::COLLECT_DAY, "months": months,
        "lock_sim": lock, "depart_sim": depart,
        "leave": [
            "Rút trước khi quỹ mua dịch vụ nào: hoàn 100% số đã góp.",
            "Rút sau khi quỹ đã mua dịch vụ: hoàn số đã góp trừ phần của mình trong các khoản không hoàn lại được.",
            "Có người thay vào (nhóm đồng ý): hoàn 100%, người thay góp bù đúng phần đó.",
        ],
        "late": "Trễ 1 kỳ: nhắc riêng. Trễ 2 kỳ liên tiếp: hỏi riêng còn đi không, kèm lựa chọn chia đợt hoặc lùi hạn.",
        "amend": "Sửa giao kèo cần 2/3 thành viên đã vào kèo đồng ý; luật mới chỉ áp cho sự việc sau khi sửa.",
    });
    store::sqlx::query("UPDATE funds SET status = 'collecting' WHERE id = $1")
        .bind(fund_id)
        .execute(&mut *conn)
        .await?;
    store::sqlx::query("UPDATE trips SET phase = 'collecting', monthly_amount = $2, pact = $3 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(monthly)
        .bind(&pact)
        .execute(&mut *conn)
        .await?;
    store::open_trip_period(conn, ctx.session.id, fund_id, 1, dates[0], monthly, now).await?;
    // Hạn chốt tiền: kiểm phần còn thiếu (BL §7.5).
    store::schedule_job(conn, ctx.session.id, Some(fund_id), "lock_check", lock, json!({ "fund_id": fund_id })).await?;
    if let Some(next) = dates.get(1) {
        let payload = json!({ "fund_id": fund_id, "no": 2, "due_at": next, "monthly": monthly });
        store::schedule_job(conn, ctx.session.id, Some(fund_id), "period_open", dates[0], payload).await?;
    }
    let text = format!(
        "Quỹ \u{201c}{title}\u{201d} đã lập: mỗi người góp {}/tháng vào ngày {} trong {months} tháng. Mọi người đọc giao kèo rồi bấm đồng ý nhé.",
        fmt_vnd(monthly),
        store::COLLECT_DAY
    );
    store::post_message(
        conn,
        NewMessage {
            session_id: ctx.session.id,
            fund_id,
            to_user: None,
            text: &text,
            card: Some(json!({ "type": "pact", "fund_id": fund_id, "destination": destination, "pact": pact })),
            draft: false,
            at_sim: now,
        },
    )
    .await?;
    Ok(fund_id)
}

type PlanRow =
    (String, String, String, i32, i32, i64, Option<DateTime<Utc>>, Option<i64>, Option<Value>, Option<Value>, String);

/// `GET /trips/:fund_id/plan`: kế hoạch, dự toán, trạng thái vote, giao kèo.
pub async fn get_plan(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let row: Option<PlanRow> = store::sqlx::query_as(
        "SELECT t.phase, t.origin, COALESCE(t.destination, ''), t.people, t.days, t.budget_per_person, t.depart_sim,
                t.monthly_amount, t.plan, t.pact, f.status
           FROM trips t JOIN funds f ON f.id = t.fund_id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3
          WHERE t.fund_id = $1 AND f.session_id = $2",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *conn)
    .await?;
    let (phase, origin, destination, people, days, budget, depart, monthly, plan_days, pact, status) =
        row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    let items: Vec<(String, String, i64, Option<Uuid>, String, Uuid)> = store::sqlx::query_as(
        "SELECT category, name, est_amount, catalog_id, status, id FROM plan_items WHERE fund_id = $1
          ORDER BY category = 'buffer', est_amount DESC",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let total: i64 = items.iter().filter(|i| i.4 != "cancelled").map(|i| i.2).sum();
    let vote: Option<(Uuid, String, DateTime<Utc>, i64, i64)> = store::sqlx::query_as(
        "SELECT v.id, v.status, v.closes_at_sim,
                (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'yes'),
                (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'no')
           FROM votes v WHERE v.fund_id = $1 AND v.subject = 'plan' ORDER BY v.closes_at_sim DESC LIMIT 1",
    )
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let my_ballot: Option<(String,)> = match &vote {
        Some(v) => {
            store::sqlx::query_as("SELECT choice FROM ballots WHERE vote_id = $1 AND user_id = $2")
                .bind(v.0)
                .bind(ctx.user.0)
                .fetch_optional(&mut *conn)
                .await?
        }
        None => None,
    };
    let (accepted, mine): (i64, Option<DateTime<Utc>>) = store::sqlx::query_as(
        "SELECT COUNT(pact_accepted_at), MAX(CASE WHEN user_id = $2 THEN pact_accepted_at END)
           FROM fund_members WHERE fund_id = $1 AND left_at IS NULL",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_one(&mut *conn)
    .await?;
    // Chủ kèo, nhóm đang vote: màn kế hoạch hiện nút bỏ / thêm hạng mục và ô nhắn sửa.
    let addable = match crate::routes::plan_edit::editable(&mut conn, &ctx, fund_id, false).await {
        Ok(e) => Some(crate::routes::plan_edit::addable(&mut conn, fund_id, &e).await?),
        Err(_) => None,
    };
    Ok(Json(json!({
        "can_edit": addable.is_some(), "addable": addable.unwrap_or_default(),
        "fund_id": fund_id, "status": status, "phase": phase, "origin": origin, "destination": destination,
        "people": people, "days": days, "budget_per_person": budget, "depart_sim": depart,
        "monthly_amount": monthly, "plan_days": plan_days, "total": total, "estimated": true,
        "items": items.iter().map(|i| json!({ "category": i.0, "name": i.1, "est_amount": i.2,
                                              "bookable": i.3.is_some(), "status": i.4, "id": i.5 })).collect::<Vec<_>>(),
        "vote": vote.map(|v| json!({ "vote_id": v.0, "status": v.1, "closes_at_sim": v.2, "yes": v.3, "no": v.4,
                                     "my_choice": my_ballot.map(|b| b.0) })),
        "pact": pact, "pact_accepted": accepted, "pact_accepted_by_me": mine.is_some(),
    })))
}

/// `POST /funds/:id/pact/accept`: thành viên đồng ý giao kèo. Bấm lại không đổi gì.
pub async fn accept_pact(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(Option<Value>,)> = store::sqlx::query_as(
        "SELECT t.pact FROM trips t JOIN funds f ON f.id = t.fund_id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3 AND m.left_at IS NULL
          WHERE t.fund_id = $1 AND f.session_id = $2",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *tx)
    .await?;
    let (pact,) = row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    if pact.is_none() {
        return Err(ApiError::Conflict("quỹ chưa lập, chưa có giao kèo"));
    }
    store::sqlx::query(
        "UPDATE fund_members SET pact_accepted_at = $3 WHERE fund_id = $1 AND user_id = $2 AND pact_accepted_at IS NULL",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .bind(ctx.session.now())
    .execute(&mut *tx)
    .await?;
    let (accepted, total): (i64, i64) = store::sqlx::query_as(
        "SELECT COUNT(pact_accepted_at), COUNT(*) FROM fund_members WHERE fund_id = $1 AND left_at IS NULL",
    )
    .bind(fund_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "fund_id": fund_id, "accepted": accepted, "members": total })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseReq {
    to: String,
}

/// `POST /trips/:fund_id/phase {to}`: chủ quỹ chuyển chuyến đi sang pha kế tiếp, chỉ đi tới (BL §7.1, quyết định 30/11).
/// Lên kèo → lập quỹ đi qua luồng vote / xác nhận; ở đây chỉ collecting → pre_trip → traveling → settling.
pub async fn set_phase(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<PhaseReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(String, Uuid)> = store::sqlx::query_as(
        "SELECT t.phase, f.owner_id FROM trips t JOIN funds f ON f.id = t.fund_id
          WHERE t.fund_id = $1 AND f.session_id = $2 FOR UPDATE OF t",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (phase, owner) = row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy chuyến đi"));
    }
    let (next, text) = match phase.as_str() {
        "collecting" => ("pre_trip", "Đã chốt tiền, chuẩn bị lên đường."),
        "pre_trip" => (
            "traveling",
            "Chuyến đi bắt đầu! Chụp bill gửi vào quỹ ở tab Bill. Biểu quyết chi từ quỹ giờ hết hạn sau 1 giờ.",
        ),
        "traveling" => ("settling", "Chuyến đi đã kết thúc. Biểu quyết chi từ quỹ trở lại hạn 24 giờ."),
        _ => return Err(ApiError::Conflict("pha này không chuyển tay được")),
    };
    if req.to != next {
        return Err(ApiError::Unprocessable(format!("chỉ chuyển được sang pha kế tiếp: {next}")));
    }
    store::sqlx::query("UPDATE trips SET phase = $2 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    let m = NewMessage {
        session_id: ctx.session.id,
        fund_id,
        to_user: None,
        text,
        card: None,
        draft: false,
        at_sim: ctx.session.now(),
    };
    store::post_message(&mut tx, m).await?;
    // Bắt đầu đi: báo ngân sách sống ngay, sau đó 07:00 mỗi sáng (worker `allowance`).
    if next == "traveling" {
        let now = ctx.session.now();
        store::sqlx::query("UPDATE trips SET traveling_at_sim = $2 WHERE fund_id = $1")
            .bind(fund_id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        store::schedule_job(&mut tx, ctx.session.id, Some(fund_id), "allowance", now, json!({ "fund_id": fund_id }))
            .await?;
    }
    // Sang pha tất toán là gửi bảng số dư luôn (quyết định 30/11).
    if next == "settling" {
        store::send_settlement(&mut tx, fund_id, ctx.session.now()).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "fund_id": fund_id, "phase": next })))
}
