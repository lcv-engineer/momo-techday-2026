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
    routes::proposals::session_people,
    state::AppState,
};

/// Mặc định BL ⚙: dự phòng 10% (§7.4), chốt tiền 14 ngày trước ngày đi (§7.1), vote 24h (§6.5).
const BUFFER_PCT: u32 = 10;
const LOCK_DAYS: i64 = 14;
const VOTE_HOURS: i64 = 24;
/// Trần mỗi quỹ (TS §12, mặc định 25 triệu): chỉ cảnh báo.
const FUND_CAP: i64 = 25_000_000;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct KickoffForm {
    pub destination: String,
    #[serde(default)]
    pub origin: Option<String>,
    pub days: u32,
    pub budget_per_person: Amount,
    pub depart_in_months: u32,
    #[serde(default)]
    pub split_mode: Option<String>,
}

/// `POST /trips`: form lên kèo thủ công (cũng là đường dự phòng khi Router lỗi).
pub async fn create(State(state): State<AppState>, ctx: Ctx, Json(f): Json<KickoffForm>) -> ApiResult<Json<Value>> {
    Ok(Json(kickoff(&state, &ctx, f).await?))
}

fn category_of(kind: &str) -> &'static str {
    match kind {
        "stay" => "stay",
        "ticket" => "activity",
        _ => "transport",
    }
}

fn category_label(category: &str, days: u32) -> String {
    match category {
        "food" => format!("Ăn uống {days} ngày"),
        "transport" => "Đi lại".into(),
        "stay" => "Chỗ ở".into(),
        _ => "Vui chơi".into(),
    }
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
    let members = session_people(&mut conn, ctx.session.id).await?;
    let people = members.len() as u32;

    let catalog: Vec<(Uuid, String, String, i64, String)> = store::sqlx::query_as(
        "SELECT id, kind, name, price, destination FROM service_catalog WHERE lower(destination) = lower($1) ORDER BY name",
    )
    .bind(f.destination.trim())
    .fetch_all(&mut *conn)
    .await?;
    let estimates: Vec<(String, i64)> = store::sqlx::query_as(
        "SELECT category, per_person_per_day FROM price_estimates WHERE lower(destination) = lower($1) ORDER BY category",
    )
    .bind(f.destination.trim())
    .fetch_all(&mut *conn)
    .await?;
    let Some(destination) = catalog.first().map(|c| c.4.clone()) else {
        return Err(ApiError::Unprocessable(format!("chưa có dữ liệu giá cho {}", f.destination.trim())));
    };

    // Planner chọn hạng mục; id lạ bị bỏ, không chọn được gì thì lấy cả danh mục.
    let entries: Vec<ai::planner::CatalogEntry> = catalog
        .iter()
        .map(|c| ai::planner::CatalogEntry { id: c.0.to_string(), kind: c.1.clone(), name: c.2.clone() })
        .collect();
    let out =
        ai::planner::plan(state.llm.as_ref(), &destination, people, f.days, f.budget_per_person.vnd(), &entries).await;
    store::log_llm_call(
        &state.pool,
        Some(ctx.session.id),
        ai::planner::ROUTE,
        state.llm.model(),
        out.latency_ms,
        out.fallback_used,
        out.error.as_deref(),
    )
    .await;
    let mut picked: Vec<&(Uuid, String, String, i64, String)> =
        catalog.iter().filter(|c| out.value.catalog_ids.contains(&c.0.to_string())).collect();
    if picked.is_empty() {
        picked = catalog.iter().collect();
    }

    // (category, name, catalog_id, est_amount)
    let mut lines: Vec<(String, String, Option<Uuid>, i64)> = picked
        .iter()
        .map(|c| (category_of(&c.1).to_string(), c.2.clone(), Some(c.0), plan::line_cost(&c.1, c.3, people, f.days)))
        .collect();
    for (category, per_day) in &estimates {
        if !lines.iter().any(|l| &l.0 == category) {
            lines.push((
                category.clone(),
                category_label(category, f.days),
                None,
                plan::per_day_cost(*per_day, people, f.days),
            ));
        }
    }
    let amounts: Vec<i64> = lines.iter().map(|l| l.3).collect();
    let total = plan::estimate(&amounts, BUFFER_PCT);
    let buffer = total - amounts.iter().sum::<i64>();

    let now = ctx.session.now();
    let depart = now
        .checked_add_months(Months::new(f.depart_in_months))
        .ok_or(ApiError::BadRequest("ngày đi không hợp lệ".into()))?;
    let lock = depart - Duration::days(LOCK_DAYS);
    let dates = store::collect_dates(now, lock);
    if dates.is_empty() {
        return Err(ApiError::Unprocessable("ngày đi quá gần, không còn kỳ góp nào trước hạn chốt".into()));
    }
    let months = dates.len() as u32;
    let monthly =
        plan::monthly_amount(total, people, months).ok_or(ApiError::Unprocessable("nhóm không có ai".into()))?;
    let over_budget = total > f.budget_per_person.vnd() * i64::from(people);

    let mut tx = state.pool.begin().await?;
    let fund_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    let title = format!("Đi {destination}");
    store::sqlx::query(
        "INSERT INTO accounts (id, user_id, session_id, type, number, holder_name) VALUES ($1,$2,$3,'fund',$4,$5)",
    )
    .bind(account_id)
    .bind(ctx.user.0)
    .bind(ctx.session.id)
    .bind(format!("QUY-{}", fund_id.simple().to_string()[..8].to_uppercase()))
    .bind(&title)
    .execute(&mut *tx)
    .await?;
    store::sqlx::query(
        "INSERT INTO funds (id, session_id, owner_id, account_id, kind, title, occasion, split_mode, deadline_sim,
                            status, created_at_sim)
         VALUES ($1,$2,$3,$4,'trip',$5,'happy',$6,$7,'draft',$8)",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(account_id)
    .bind(&title)
    .bind(split_mode)
    .bind(lock)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    for m in &members {
        store::sqlx::query("INSERT INTO fund_members (fund_id, user_id, role) VALUES ($1,$2,$3)")
            .bind(fund_id)
            .bind(m)
            .bind(if *m == ctx.user.0 { "owner" } else { "member" })
            .execute(&mut *tx)
            .await?;
    }
    let plan_days = serde_json::to_value(&out.value.days).expect("plan serializes");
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
    .bind(f.budget_per_person.vnd())
    .bind(depart)
    .bind(store::COLLECT_DAY as i32)
    .bind(monthly)
    .bind(LOCK_DAYS as i32)
    .bind(BUFFER_PCT as i32)
    .bind(&plan_days)
    .execute(&mut *tx)
    .await?;
    let mut items = vec![];
    for (category, name, catalog_id, amount) in
        lines.iter().chain(std::iter::once(&("buffer".to_string(), format!("Dự phòng {BUFFER_PCT}%"), None, buffer)))
    {
        if *amount <= 0 {
            continue;
        }
        store::sqlx::query(
            "INSERT INTO plan_items (id, fund_id, category, name, est_amount, catalog_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(category)
        .bind(name)
        .bind(amount)
        .bind(catalog_id)
        .execute(&mut *tx)
        .await?;
        items.push(
            json!({ "category": category, "name": name, "est_amount": amount, "bookable": catalog_id.is_some() }),
        );
    }
    let question = format!(
        "Kế hoạch {destination} {} ngày: dự toán {} (ước tính), mỗi người góp {}/tháng trong {months} tháng. Cả nhóm vote nhé!",
        f.days,
        fmt_vnd(total),
        fmt_vnd(monthly)
    );
    let vote_id = store::open_vote(
        &mut tx,
        ctx.session.id,
        fund_id,
        "plan",
        Some(fund_id),
        ctx.user.0,
        &question,
        now + Duration::hours(VOTE_HOURS),
        now,
    )
    .await?;
    tx.commit().await?;

    Ok(json!({
        "fund_id": fund_id,
        "vote_id": vote_id,
        "card": {
            "type": "trip_plan", "destination": destination, "origin": origin, "people": people, "days": f.days,
            "plan_days": plan_days, "items": items, "total": total, "monthly_amount": monthly, "months": months,
            "depart_sim": depart, "lock_sim": lock, "first_due_sim": dates[0],
            "over_budget": over_budget, "over_cap": total > FUND_CAP, "estimated": true,
            "plan_fallback": out.fallback_used,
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
    let items: Vec<(String, String, i64, Option<Uuid>, String)> = store::sqlx::query_as(
        "SELECT category, name, est_amount, catalog_id, status FROM plan_items WHERE fund_id = $1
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
    Ok(Json(json!({
        "fund_id": fund_id, "status": status, "phase": phase, "origin": origin, "destination": destination,
        "people": people, "days": days, "budget_per_person": budget, "depart_sim": depart,
        "monthly_amount": monthly, "plan_days": plan_days, "total": total, "estimated": true,
        "items": items.iter().map(|i| json!({ "category": i.0, "name": i.1, "est_amount": i.2,
                                              "bookable": i.3.is_some(), "status": i.4 })).collect::<Vec<_>>(),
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
