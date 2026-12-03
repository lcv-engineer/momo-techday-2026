//! Tất toán, báo cáo, Trip Wrapped (BL §6.6, §6.7, §7.7, §7.8; TS §6).
//!
//! Mọi con số do code tính từ dữ liệu. Câu chữ: câu mẫu ghép từ đúng các số đó; khi quỹ đã đóng,
//! LLM viết lại một lần (`report.narrate`, `wrapped.caption`, mọi số phải có trong dữ liệu) và được giữ lại.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use domain::confirm::Readiness;
use serde::Deserialize;
use serde_json::{json, Value};
use store::{fmt_vnd, sqlx::PgConnection};
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::access::member_role,
    state::AppState,
};

/// Quỹ đã đóng: lấy câu LLM đã viết (cột `column`), chưa có thì gọi `write` một lần và giữ lại.
/// Quỹ chưa đóng: `None`, dùng câu mẫu (số liệu còn đổi). Trả về (giá trị, LLM viết hay câu mẫu).
async fn ai_text<T, F, Fut>(
    state: &AppState,
    ctx: &Ctx,
    fund_id: Uuid,
    column: &str,
    route: &str,
    write: F,
) -> ApiResult<Option<(T, bool)>>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
    F: FnOnce(std::sync::Arc<dyn ai::LlmClient>) -> Fut,
    Fut: std::future::Future<Output = ai::Outcome<T>>,
{
    let sql = format!("SELECT status, {column} FROM funds WHERE id = $1");
    let (status, cached): (String, Option<Value>) =
        store::sqlx::query_as(&sql).bind(fund_id).fetch_one(&state.pool).await?;
    if status != "closed" {
        return Ok(None);
    }
    if let Some(v) = cached.and_then(|v| serde_json::from_value::<(T, bool)>(v).ok()) {
        return Ok(Some(v));
    }
    let llm = state.llm_for(ctx.session.id).await;
    let out = write(llm.clone()).await;
    state.log_llm(ctx.session.id, route, llm.as_ref(), &out).await;
    let pair = (out.value, !out.fallback_used);
    let sql = format!("UPDATE funds SET {column} = $2 WHERE id = $1 AND {column} IS NULL");
    store::sqlx::query(&sql).bind(fund_id).bind(json!(pair)).execute(&state.pool).await?;
    Ok(Some(pair))
}

async fn owner_of(conn: &mut PgConnection, fund_id: Uuid) -> ApiResult<Uuid> {
    let (owner,): (Uuid,) =
        store::sqlx::query_as("SELECT owner_id FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
    Ok(owner)
}

/// `GET /funds/:id/settlement`: phần của mình + tổng của quỹ. Chủ quỹ thấy thêm ai báo sai và việc còn chặn tất toán.
pub async fn get(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    member_role(&mut conn, &ctx, fund_id).await?;
    let is_owner = owner_of(&mut conn, fund_id).await? == ctx.user.0;
    let (status, until): (String, Option<DateTime<Utc>>) =
        store::sqlx::query_as("SELECT status, settle_until_sim FROM funds WHERE id = $1")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    let t = store::settlement_table(&mut conn, fund_id).await?;
    let now = ctx.session.now();
    let readiness = store::settlement_readiness(&mut conn, fund_id, now).await?;
    let confirms: Vec<(Uuid, String, Option<String>, String)> = store::sqlx::query_as(
        "SELECT c.user_id, c.status, c.note, u.display_name FROM settlement_confirms c JOIN users u ON u.id = c.user_id
          WHERE c.fund_id = $1 ORDER BY c.at_sim",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let mine = t.rows.iter().find(|r| r.user_id == ctx.user.0);
    let my_confirm = confirms.iter().find(|c| c.0 == ctx.user.0).map(|c| json!({ "status": c.1, "note": c.2 }));
    let mut out = json!({
        "status": status, "until_sim": until, "readiness": readiness,
        "mine": mine, "my_confirm": my_confirm,
        "members": t.rows.len(),
        "confirmed": confirms.iter().filter(|c| c.1 == "ok").count(),
        "fund_balance": t.fund_balance,
        "contributed": t.rows.iter().map(|r| r.contributed).sum::<i64>(),
        "spent": t.rows.iter().map(|r| r.spent).sum::<i64>(),
        "is_owner": is_owner,
    });
    // Tiền sang chuyến sau: lựa chọn của mình, tổng đang giữ (không nêu ai giữ), có trừ vào chuyến sau được không.
    let choices: Vec<(Uuid, String, Option<i64>)> =
        store::sqlx::query_as("SELECT user_id, kind, amount FROM carry_choices WHERE fund_id = $1")
            .bind(fund_id)
            .fetch_all(&mut *conn)
            .await?;
    let bal = |u: Uuid| t.rows.iter().find(|r| r.user_id == u).map_or(0, |r| r.balance);
    let kept: i64 = choices.iter().filter(|c| c.1 == "keep").map(|c| bal(c.0).max(0)).sum();
    let deferred: i64 = choices.iter().filter(|c| c.1 == "defer").map(|c| (-bal(c.0)).max(0)).sum();
    let (carried_to,): (Option<Uuid>,) =
        store::sqlx::query_as("SELECT carried_to FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
    let my_choice = choices.iter().find(|c| c.0 == ctx.user.0).map(|c| c.1.clone());
    let my_balance = mine.map_or(0, |r| r.balance);
    out["carry"] = json!({
        "my_choice": my_choice,
        "kept_total": kept,
        "can_defer": my_balance < 0 && my_choice.as_deref() != Some("defer") && kept - deferred >= -my_balance,
        "carried_to": carried_to,
        // Sau tất toán: tiền còn trong quỹ là phần giữ cho chuyến sau.
        "reserved": if status == "closed" && carried_to.is_none() { t.fund_balance } else { 0 },
    });
    // Giữa chuyến (chưa gửi bảng, quỹ đang góp / đang tiêu): số dư là tạm tính theo bill đã gửi (03/12).
    out["preview"] = json!(status == "collecting" || status == "spending");
    // Khoản góp bù đang mở của mình (mã góp để hiện QR chuyển khoản, số còn phải góp).
    let top: Option<(Uuid, String, i64)> = store::sqlx::query_as(&format!(
        "SELECT o.id, o.pay_code, (o.amount_due - {})::BIGINT FROM obligations o JOIN periods pe ON pe.id = o.period_id
          WHERE pe.fund_id = $1 AND pe.shortfall AND o.user_id = $2 AND o.parent_id IS NULL
            AND o.amount_due > {} ORDER BY pe.no DESC LIMIT 1",
        store::PAID_SQL,
        store::PAID_SQL
    ))
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *conn)
    .await?;
    out["my_top_up"] =
        json!(top.map(|(id, code, left)| json!({ "obligation_id": id, "pay_code": code, "remaining": left })));
    if !t.open_bills.is_empty() {
        out["open_bill_ids"] = json!(t.open_bills);
    }
    // Bill chờ xác nhận (03/12): chưa tính vào số dư; ai cũng thấy để vào xác nhận.
    out["pending_bill_ids"] = json!(t.pending_bills);
    if is_owner {
        // Chủ quỹ thấy số dư cả nhóm; thành viên chỉ thấy phần của mình (BL D3: không nêu ai đang thiếu).
        out["rows"] = json!(t
            .rows
            .iter()
            .map(|r| json!({ "user_id": r.user_id, "name": r.name, "contributed": r.contributed, "spent": r.spent,
                             "balance": r.balance }))
            .collect::<Vec<_>>());
        out["disputes"] =
            confirms.iter().filter(|c| c.1 == "dispute").map(|c| json!({ "name": c.3, "note": c.2 })).collect();
        out["cash_held"] = json!(t.cash_held);
        out["unassigned"] = json!(t.unassigned);
        out["open_bills"] = json!(t.open_bills);
        out["can_settle"] = json!(
            status == "confirming"
                && readiness == Readiness::Ready
                && t.unassigned == 0
                && t.open_bills.is_empty()
                && t.pending_bills.is_empty()
        );
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarryReq {
    /// `keep` (giữ cho chuyến sau), `defer` (trừ vào chuyến sau) hoặc `null` (hoàn / góp như thường).
    choice: Option<String>,
}

/// `POST /funds/:id/settlement/carry {choice}`: chỉ cho phần của chính người gọi.
pub async fn carry(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<CarryReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    store::set_carry_choice(&mut tx, fund_id, ctx.user.0, req.choice.as_deref()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "choice": req.choice })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfirmReq {
    status: String,
    #[serde(default)]
    note: Option<String>,
}

/// `POST /funds/:id/settlement/confirm {status: ok|dispute, note?}`: chỉ ghi cho chính người gọi (TS §11).
pub async fn confirm(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<ConfirmReq>,
) -> ApiResult<Json<Value>> {
    let dispute = match req.status.as_str() {
        "ok" => false,
        "dispute" => true,
        _ => return Err(ApiError::BadRequest("status phải là ok hoặc dispute".into())),
    };
    let note = req.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if dispute && note.is_none() {
        return Err(ApiError::Unprocessable("ghi rõ khoản nào sai".into()));
    }
    if note.is_some_and(|n| n.chars().count() > 500) {
        return Err(ApiError::BadRequest("ghi chú tối đa 500 ký tự".into()));
    }
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    let readiness = store::confirm_settlement(&mut tx, fund_id, ctx.user.0, dispute, note, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "status": req.status, "readiness": readiness })))
}

/// `POST /funds/:id/settlement/resend`: chủ quỹ gửi lại bảng sau khi sửa (xóa xác nhận cũ, hạn 48h mới).
pub async fn resend(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    if owner_of(&mut tx, fund_id).await? != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy quỹ"));
    }
    let (status,): (String,) = store::sqlx::query_as("SELECT status FROM funds WHERE id = $1 FOR UPDATE")
        .bind(fund_id)
        .fetch_one(&mut *tx)
        .await?;
    if status != "confirming" {
        return Err(ApiError::Conflict("quỹ chưa gửi bảng số dư hoặc đã tất toán"));
    }
    store::send_settlement(&mut tx, fund_id, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!({ "fund_id": fund_id, "status": "confirming" })))
}

/// `POST /funds/:id/settle`: chủ quỹ hoàn tiền khi đã đủ xác nhận (BL §6.7 bước 2).
pub async fn settle(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    if owner_of(&mut tx, fund_id).await? != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy quỹ"));
    }
    let res = store::settle_fund(&mut tx, fund_id, ctx.session.now()).await?;
    tx.commit().await?;
    Ok(Json(json!(res)))
}

fn category_label(c: &str) -> &'static str {
    match c {
        "transport" => "Đi lại",
        "stay" => "Chỗ ở",
        "food" => "Ăn uống",
        "activity" => "Vui chơi",
        "buffer" => "Dự phòng",
        _ => "Bill trong chuyến",
    }
}

type ExpenseRow = (Uuid, String, String, i64, String, Option<String>, bool, Option<String>, DateTime<Utc>);

/// Số liệu dùng chung cho báo cáo và Wrapped.
struct Facts {
    title: String,
    expenses: Vec<ExpenseRow>,
    /// (hạng mục, dự toán, thực chi)
    by_category: Vec<(String, Option<i64>, i64)>,
    budget: i64,
    trip: Option<(i32, Option<DateTime<Utc>>, Option<String>)>,
}

async fn facts(conn: &mut PgConnection, fund_id: Uuid) -> ApiResult<Facts> {
    let (title,): (String,) =
        store::sqlx::query_as("SELECT title FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
    // Khoản chi đã tính vào tất toán: `paid` (bill bị phản đối người ứng tự chịu, không tính).
    let expenses: Vec<ExpenseRow> = store::sqlx::query_as(
        "SELECT e.id, e.merchant, COALESCE(p.category, e.category), e.amount, e.payer, a.display_name,
                e.receipt_id IS NOT NULL, e.no_receipt_reason, e.created_at_sim
           FROM expenses e LEFT JOIN plan_items p ON p.id = e.plan_item_id LEFT JOIN users a ON a.id = e.advanced_by
          WHERE e.fund_id = $1 AND e.status = 'paid' ORDER BY e.created_at_sim, e.id",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let planned: Vec<(String, i64)> = store::sqlx::query_as(
        "SELECT category, SUM(est_amount)::BIGINT FROM plan_items WHERE fund_id = $1 AND status <> 'cancelled'
          GROUP BY category ORDER BY category",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut by_category: Vec<(String, Option<i64>, i64)> =
        planned.iter().map(|(c, est)| (c.clone(), Some(*est), 0)).collect();
    for e in &expenses {
        let key = if planned.iter().any(|(c, _)| *c == e.2) { e.2.clone() } else { String::new() };
        match by_category.iter_mut().find(|c| c.0 == key) {
            Some(c) => c.2 += e.3,
            None => by_category.push((key, None, e.3)),
        }
    }
    let budget = planned.iter().map(|p| p.1).sum();
    let trip: Option<(i32, Option<DateTime<Utc>>, Option<String>)> =
        store::sqlx::query_as("SELECT days, depart_sim, destination FROM trips WHERE fund_id = $1")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(Facts { title, expenses, by_category, budget, trip })
}

/// `GET /funds/:id/report` (BL §6.6, §7.8): thu theo nguồn, từng khoản chi, dự toán so với thực chi, bảng số dư.
pub async fn report(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    member_role(&mut conn, &ctx, fund_id).await?;
    let f = facts(&mut conn, fund_id).await?;
    let t = store::settlement_table(&mut conn, fund_id).await?;
    let income: Vec<(String, i64)> = store::sqlx::query_as(
        // Ví Trả Sau gộp vào "ví": không ai biết ai dùng Ví Trả Sau (BL §8.3).
        "SELECT CASE source WHEN 'bnpl_sim' THEN 'wallet' ELSE source END AS s, SUM(amount)::BIGINT FROM payments
          WHERE fund_id = $1 AND (source <> 'cash' OR cash_state = 'confirmed') GROUP BY s ORDER BY s",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let income_total: i64 = income.iter().map(|i| i.1).sum();
    let spent: i64 = f.expenses.iter().map(|e| e.3).sum();
    let advanced: i64 = t.rows.iter().map(|r| r.advanced).sum();
    let mut summary = format!(
        "{}: thu {}, đã chi {} (gồm {} tiền túi ứng trả hộ), quỹ còn {}.",
        f.title,
        fmt_vnd(income_total),
        fmt_vnd(spent),
        fmt_vnd(advanced),
        fmt_vnd(t.fund_balance)
    );
    if f.budget > 0 {
        let diff = f.budget - spent;
        summary.push_str(&if diff >= 0 {
            format!(" Thấp hơn dự toán {}.", fmt_vnd(diff))
        } else {
            format!(" Vượt dự toán {}.", fmt_vnd(-diff))
        });
    }
    let biggest = f.expenses.iter().max_by_key(|e| e.3);
    let narr_facts = json!({
        "fund": f.title,
        "income_total": income_total, "income_total_text": fmt_vnd(income_total),
        "spent": spent, "spent_text": fmt_vnd(spent),
        "advanced": advanced, "advanced_text": fmt_vnd(advanced),
        "fund_balance": t.fund_balance, "fund_balance_text": fmt_vnd(t.fund_balance),
        "budget": f.budget, "budget_text": fmt_vnd(f.budget),
        "budget_minus_spent": f.budget - spent, "budget_minus_spent_text": fmt_vnd((f.budget - spent).abs()),
        "by_category": f.by_category.iter().map(|(c, est, actual)| json!({
            "category": category_label(c), "budget_text": est.map(fmt_vnd), "actual_text": fmt_vnd(*actual),
            "budget": est, "actual": actual,
        })).collect::<Vec<_>>(),
        "biggest": biggest.map(|b| json!({ "merchant": b.1, "amount": b.3, "amount_text": fmt_vnd(b.3) })),
        "no_receipt_count": f.expenses.iter().filter(|e| !e.6).count(),
        "template_summary": summary,
    });
    let fallback = ai::narrate::Narration { summary: summary.clone(), highlights: vec![] };
    let written = ai_text(&state, &ctx, fund_id, "report_ai", ai::narrate::REPORT_ROUTE, |llm| async move {
        ai::narrate::report(llm.as_ref(), &narr_facts, fallback).await
    })
    .await?;
    let (narration, ai_written) = written.unwrap_or((ai::narrate::Narration { summary, highlights: vec![] }, false));
    Ok(Json(json!({
        "title": f.title,
        "summary": narration.summary,
        "highlights": narration.highlights,
        "ai_written": ai_written,
        "income": income.iter().map(|(s, a)| json!({ "source": s, "amount": a })).collect::<Vec<_>>(),
        "income_total": income_total,
        "expenses": f.expenses.iter().map(|e| json!({
            "id": e.0, "merchant": e.1, "category": category_label(&e.2), "amount": e.3, "payer": e.4,
            "advanced_by": e.5, "has_receipt": e.6, "no_receipt_reason": e.7, "at_sim": e.8,
        })).collect::<Vec<_>>(),
        "spent": spent,
        "budget": f.budget,
        "by_category": f.by_category.iter().map(|(c, est, actual)| json!({
            "category": category_label(c), "budget": est, "actual": actual,
        })).collect::<Vec<_>>(),
        "fund_balance": t.fund_balance,
        "cash_held": t.cash_held,
        "balances": t.rows,
        // Code chưa mô phỏng sinh lời (Túi Thần Tài), nên không có dòng tiền lãi; không ghi số không có.
        "interest": Value::Null,
    })))
}

/// `GET /funds/:id/wrapped` (BL §7.8): thẻ tổng kết, không có thông tin riêng (ai thiếu, ai chia đợt, ai rút).
pub async fn wrapped(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    member_role(&mut conn, &ctx, fund_id).await?;
    let f = facts(&mut conn, fund_id).await?;
    let (people,): (i64,) = store::sqlx::query_as(
        "SELECT COUNT(*) FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let (first_pay,): (Option<DateTime<Utc>>,) =
        store::sqlx::query_as("SELECT MIN(created_at_sim) FROM payments WHERE fund_id = $1")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    let total: i64 = f.expenses.iter().map(|e| e.3).sum();
    let days = f.trip.as_ref().map(|t| i64::from(t.0));
    let per_person_day = days.filter(|d| *d > 0 && people > 0).map(|d| total / people / d);
    let biggest = f.expenses.iter().max_by_key(|e| e.3);
    let top = f.by_category.iter().filter(|c| c.2 > 0).max_by_key(|c| c.2);
    let saving_days = match (first_pay, f.trip.as_ref().and_then(|t| t.1)) {
        (Some(a), Some(b)) if b > a => Some((b - a).num_days()),
        _ => None,
    };
    let destination = f.trip.as_ref().and_then(|t| t.2.clone());

    let mut lines = vec![format!("{} người, tổng chi {}.", people, fmt_vnd(total))];
    if let (Some(v), Some(d)) = (per_person_day, days) {
        lines.push(format!("Trung bình mỗi người {} một ngày trong {d} ngày.", fmt_vnd(v)));
    }
    if let Some(b) = biggest {
        let name = if b.1.is_empty() { "một khoản chi" } else { b.1.as_str() };
        lines.push(format!("Khoản lớn nhất: {name}, {}.", fmt_vnd(b.3)));
    }
    if let Some(c) = top {
        lines.push(format!("Tốn nhất: {}, {}.", category_label(&c.0), fmt_vnd(c.2)));
    }
    if let Some(d) = saving_days {
        lines.push(format!("Cả nhóm tích lũy {d} ngày trước khi đi."));
    }
    if f.budget > 0 {
        lines.push(format!("Dự toán {}, thực chi {}.", fmt_vnd(f.budget), fmt_vnd(total)));
    }
    let cap_facts = json!({
        "destination": destination, "people": people, "days": days,
        "total_spent": total, "total_spent_text": fmt_vnd(total),
        "per_person_per_day": per_person_day, "per_person_per_day_text": per_person_day.map(fmt_vnd),
        "biggest": biggest.map(|b| json!({ "merchant": b.1, "amount": b.3, "amount_text": fmt_vnd(b.3) })),
        "top_category": top.map(|c| json!({ "category": category_label(&c.0), "amount": c.2, "amount_text": fmt_vnd(c.2) })),
        "saving_days": saving_days,
        "budget": f.budget, "budget_text": fmt_vnd(f.budget),
        "template_lines": lines,
    });
    let fallback = lines.clone();
    let written = ai_text(&state, &ctx, fund_id, "wrapped_ai", ai::narrate::WRAPPED_ROUTE, |llm| async move {
        ai::narrate::wrapped(llm.as_ref(), &cap_facts, fallback).await
    })
    .await?;
    let (lines, ai_written) = match written {
        Some((c, w)) => (c.lines, w),
        None => (lines, false),
    };
    Ok(Json(json!({
        "ai_written": ai_written,
        "title": f.title, "destination": destination, "people": people, "total_spent": total,
        "per_person_per_day": per_person_day, "days": days,
        "biggest": biggest.map(|b| json!({ "merchant": b.1, "amount": b.3 })),
        "top_category": top.map(|c| json!({ "category": category_label(&c.0), "amount": c.2 })),
        "saving_days": saving_days, "budget": f.budget, "interest": Value::Null,
        "lines": lines,
    })))
}

/// `POST /funds/:id/settlement/top-up`: người đang thiếu (số dư âm, kể cả giữa chuyến) mở khoản góp đúng bằng phần
/// thiếu; trả `obligation_id` để trả bằng ví như mọi kỳ góp (03/12).
pub async fn top_up(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    let (status,): (String,) = store::sqlx::query_as("SELECT status FROM funds WHERE id = $1 FOR UPDATE")
        .bind(fund_id)
        .fetch_one(&mut *tx)
        .await?;
    if status == "closed" || status == "cancelled" || status == "draft" {
        return Err(ApiError::Conflict("quỹ chưa lập hoặc đã đóng"));
    }
    let t = store::settlement_table(&mut tx, fund_id).await?;
    let owe = t.rows.iter().find(|r| r.user_id == ctx.user.0).map_or(0, |r| -r.balance);
    let id = store::open_top_up(&mut tx, fund_id, ctx.user.0, owe, ctx.session.now()).await?;
    tx.commit().await?;
    let (code,): (String,) =
        store::sqlx::query_as("SELECT pay_code FROM obligations WHERE id = $1").bind(id).fetch_one(&state.pool).await?;
    Ok(Json(json!({ "obligation_id": id, "amount": owe, "pay_code": code })))
}
