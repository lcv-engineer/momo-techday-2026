//! Chi + bill (BL §6.5, §7.6; TS §6): chụp bill, đọc bill, chia bill, nhận món, chi từ quỹ.
//!
//! - Người ứng tiền túi (`payer = member`): khoản chi ghi `paid` ngay, cộng vào phần đã góp khi tất toán.
//! - Quỹ trả (`payer = fund`): không vượt số dư; Quỹ minh bạch và vượt ngưỡng → cả nhóm biểu quyết,
//!   còn lại → proposal cho chủ quỹ bấm xác nhận (giống mua dịch vụ). Tiền chỉ đi trong `store::pay_expense`.
//! - Đọc bill chạy nền; phần chia luôn do `domain::bill::split` tính.

use std::collections::HashMap;

use axum::{
    extract::{Multipart, Path, State},
    http::header,
    response::{IntoResponse, Response},
    Json,
};
use chrono::Duration;
use domain::{threshold, AccountId};
use serde::Deserialize;
use serde_json::{json, Value};
use store::sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    receipts::sniff,
    routes::access::member_role,
    state::AppState,
};

const MAX_IMAGE: usize = 2 * 1024 * 1024;
/// Chờ Lambda tối đa 60 giây (giờ thật), quá thì nhập tay.
const LAMBDA_WAIT_SECS: i64 = 60;

struct Upload {
    image: Option<Vec<u8>>,
    amount: i64,
    payer: &'static str,
    reason: Option<String>,
}

fn bad(msg: &str) -> ApiError {
    ApiError::BadRequest(msg.into())
}

async fn read_upload(mut mp: Multipart) -> ApiResult<Upload> {
    let (mut image, mut amount, mut payer, mut reason) = (None, None, None, None);
    while let Some(field) = mp.next_field().await.map_err(|e| ApiError::BadRequest(format!("form lỗi: {e}")))? {
        let name = field.name().unwrap_or("").to_string();
        let bytes = field.bytes().await.map_err(|e| ApiError::BadRequest(format!("form lỗi: {e}")))?;
        let text = || String::from_utf8_lossy(&bytes).trim().to_string();
        match name.as_str() {
            "image" if !bytes.is_empty() => image = Some(bytes.to_vec()),
            "image" => {}
            "amount" => amount = text().parse::<i64>().ok(),
            "payer" => payer = Some(text()),
            "no_receipt_reason" => reason = Some(text()).filter(|r| !r.is_empty()),
            _ => return Err(bad("trường không hỗ trợ")),
        }
    }
    let amount = amount.filter(|a| (1..=1_000_000_000).contains(a)).ok_or(bad("amount phải từ 1 đến 1.000.000.000"))?;
    let payer = match payer.as_deref() {
        Some("member") => "member",
        Some("fund") => "fund",
        _ => return Err(bad("payer phải là member hoặc fund")),
    };
    if image.as_ref().is_some_and(|i| i.len() > MAX_IMAGE) {
        return Err(bad("ảnh tối đa 2 MB"));
    }
    if image.is_none() && reason.is_none() {
        return Err(bad("không có ảnh bill thì ghi lý do"));
    }
    if reason.as_ref().is_some_and(|r| r.chars().count() > 200) {
        return Err(bad("lý do tối đa 200 ký tự"));
    }
    Ok(Upload { image, amount, payer, reason })
}

type FundRow = (String, Uuid, Uuid, bool, i32, i64, String);

/// `POST /funds/:id/expenses` (multipart: `image`, `amount`, `payer`, `no_receipt_reason`)
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    mp: Multipart,
) -> ApiResult<Json<Value>> {
    let up = read_upload(mp).await?;
    let mime = match &up.image {
        Some(b) => Some(sniff(b).ok_or(bad("chỉ nhận ảnh JPEG, PNG hoặc WebP"))?),
        None => None,
    };
    let mut tx = state.pool.begin().await?;
    member_role(&mut tx, &ctx, fund_id).await?;
    let (status, owner, account, transparent, pct, abs, split): FundRow = store::sqlx::query_as(
        "SELECT status, owner_id, account_id, transparent, vote_pct, vote_abs, split_mode FROM funds WHERE id = $1 FOR UPDATE",
    )
    .bind(fund_id)
    .fetch_one(&mut *tx)
    .await?;
    // Bill đến lúc nào cũng được (họp trước khi đi, quên upload của kỳ trước), nên không chặn theo trạng thái quỹ.
    // Quỹ trả vẫn qua kiểm tra số dư bên dưới; riêng khi đang chốt số dư thì không chi thêm từ quỹ (Σ số dư = tiền quỹ).
    if status == "confirming" && up.payer == "fund" {
        return Err(ApiError::Conflict("quỹ đang chốt số dư, chưa trả thêm từ quỹ được; ghi là tiền túi ứng trước"));
    }
    let now = ctx.session.now();
    let balance = store::balance(&mut tx, AccountId(account)).await?;
    if up.payer == "fund" && balance < up.amount {
        return Err(ApiError::Unprocessable(format!(
            "quỹ mới có {}, chưa đủ trả bill này; nhóm có thể mở kỳ góp thêm",
            store::fmt_vnd(balance)
        )));
    }

    let receipt_id = up.image.as_ref().map(|_| Uuid::new_v4());
    let key = receipt_id.map(|r| format!("receipts/{r}"));
    if let (Some(bytes), Some(mime), Some(key)) = (&up.image, mime, &key) {
        let s3 = state.receipts.uses_s3();
        if s3 {
            // Ảnh lên S3 trước khi ghi DB. shortcut: DB lỗi sau bước này thì còn một ảnh mồ côi trong bucket.
            state.receipts.put(key, mime, bytes.clone()).await.map_err(|e| {
                tracing::error!(error = %e, "put receipt to S3 failed");
                ApiError::Upstream("không lưu được ảnh bill, thử lại sau")
            })?;
        }
        store::sqlx::query("INSERT INTO receipts (id, fund_id, mime, bytes, s3_key) VALUES ($1,$2,$3,$4,$5)")
            .bind(receipt_id)
            .bind(fund_id)
            .bind(mime)
            .bind(if s3 { None } else { Some(bytes) })
            .bind(if s3 { Some(key) } else { None })
            .execute(&mut *tx)
            .await?;
    }

    let expense_id = Uuid::new_v4();
    let member = up.payer == "member";
    store::sqlx::query(
        "INSERT INTO expenses (id, fund_id, created_by, payer, advanced_by, amount, receipt_id, no_receipt_reason,
                               split, status, created_at_sim)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(expense_id)
    .bind(fund_id)
    .bind(ctx.user.0)
    .bind(up.payer)
    .bind(member.then_some(ctx.user.0))
    .bind(up.amount)
    .bind(receipt_id)
    .bind(&up.reason)
    .bind(&split)
    .bind(if member { "paid" } else { "draft" })
    .bind(now)
    .execute(&mut *tx)
    .await?;
    // Người có mặt mặc định là cả nhóm (BL §7.6), trừ người được tặng.
    store::sqlx::query(
        "INSERT INTO expense_present (expense_id, user_id)
         SELECT $1, m.user_id FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $2 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id",
    )
    .bind(expense_id)
    .bind(fund_id)
    .execute(&mut *tx)
    .await?;

    // Xác nhận bill (03/12): mọi người có tên trong bill xác nhận; bill chỉ tính vào số dư khi đã chốt.
    store::open_bill_confirm(&mut tx, expense_id, now).await?;
    let mut out = json!({ "expense_id": expense_id, "receipt_id": receipt_id, "reading": receipt_id.is_some() });
    let over = transparent && threshold::needs_vote(up.amount, balance, i64::from(pct), abs, 0);
    if member && over {
        // Khoản ứng trên ngưỡng: nhóm có 24h để phản đối (BL §7.6).
        store::open_contest(&mut tx, expense_id, now).await?;
        out["contest_hours"] = json!(store::CONTEST_HOURS);
    }
    if !member {
        let amount = store::fmt_vnd(up.amount);
        // Chưa biết tên quán nên chưa cộng dồn cùng người nhận; `store::recheck_threshold` làm khi có tên quán.
        if over {
            store::sqlx::query("UPDATE expenses SET status = 'voting' WHERE id = $1")
                .bind(expense_id)
                .execute(&mut *tx)
                .await?;
            let question = format!("Chi {amount} từ quỹ cho bill này? Khoản này vượt ngưỡng nên cả nhóm biểu quyết.");
            let hours = store::spend_vote_hours(&mut tx, fund_id).await?;
            let closes = now + Duration::hours(hours);
            out["vote_hours"] = json!(hours);
            let vote_id = store::open_vote(
                &mut tx,
                ctx.session.id,
                fund_id,
                "expense",
                Some(expense_id),
                ctx.user.0,
                &question,
                closes,
                now,
            )
            .await?;
            out["vote_id"] = json!(vote_id);
        } else {
            let text = format!("Xác nhận chi {amount} từ quỹ cho bill mới.");
            let payload = json!({ "expense_id": expense_id });
            let id = store::owner_proposal(&mut tx, ctx.session.id, fund_id, owner, "pay_expense", payload, &text, now)
                .await?;
            out["proposal_id"] = json!(id);
        }
    }
    if let (Some(rid), true) = (receipt_id, state.receipts.uses_lambda()) {
        let give_up = chrono::Utc::now() + Duration::seconds(LAMBDA_WAIT_SECS);
        let payload = json!({ "receipt_id": rid, "give_up_at": give_up });
        store::schedule_job(&mut tx, ctx.session.id, Some(fund_id), "receipt_result", now, payload).await?;
    }
    tx.commit().await?;

    match (receipt_id, up.image, mime, key) {
        (Some(rid), Some(bytes), Some(mime), Some(key)) => {
            if state.receipts.uses_lambda() {
                let invoked = if state.llm_allowed(ctx.session.id).await {
                    state.receipts.invoke(rid, &key, mime).await
                } else {
                    Err("vượt hạn mức gọi LLM của sandbox".into())
                };
                if let Err(e) = invoked {
                    tracing::warn!(error = %e, "receipt lambda not invoked, manual entry");
                    apply_result(&state, ctx.session.id, rid, None).await?;
                }
            } else {
                let image = ai::Image { media_type: mime.to_string(), data: bytes };
                tokio::spawn(read_direct(state.clone(), ctx.session.id, rid, image));
            }
        }
        _ => {
            let mut tx = state.pool.begin().await?;
            store::announce(&mut tx, expense_id, now).await?;
            tx.commit().await?;
        }
    }
    Ok(Json(out))
}

/// `POST /funds/:id/receipts/read` (multipart: `image`): đọc bill trước khi gửi để điền sẵn số tiền.
/// Không ghi gì; người gửi vẫn kiểm và bấm Gửi. Đọc không được → `total: null`, người dùng tự gõ.
/// shortcut: bill được đọc hai lần (ở đây và khi gửi), nhân đôi lượt LLM; dùng lại kết quả khi cần tiết kiệm hạn mức.
pub async fn read_receipt(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    mut mp: Multipart,
) -> ApiResult<Json<Value>> {
    member_role(&mut *state.pool.acquire().await?, &ctx, fund_id).await?;
    let mut image = None;
    while let Some(field) = mp.next_field().await.map_err(|e| ApiError::BadRequest(format!("form lỗi: {e}")))? {
        if field.name() != Some("image") {
            return Err(bad("trường không hỗ trợ"));
        }
        image = Some(field.bytes().await.map_err(|e| ApiError::BadRequest(format!("form lỗi: {e}")))?);
    }
    let bytes = image.filter(|b| !b.is_empty()).ok_or(bad("thiếu ảnh bill"))?;
    if bytes.len() > MAX_IMAGE {
        return Err(bad("ảnh tối đa 2 MB"));
    }
    let mime = sniff(&bytes).ok_or(bad("chỉ nhận ảnh JPEG, PNG hoặc WebP"))?;
    let llm = state.llm_for(ctx.session.id).await;
    let image = ai::Image { media_type: mime.to_string(), data: bytes.to_vec() };
    let (out, summed) = ai::receipt::read(llm.as_ref(), image).await;
    state.log_llm(ctx.session.id, ai::receipt::ROUTE, llm.as_ref(), &out).await;
    // `summed`: bill không in tổng, `total` do code cộng từ các món (giao diện ghi rõ để người gửi kiểm lại).
    Ok(Json(if out.fallback_used {
        json!({ "total": null, "merchant": null, "summed": false })
    } else {
        json!({ "total": out.value.total, "merchant": out.value.merchant, "summed": summed })
    }))
}

/// Không có Lambda: gọi `receipt.extract` ngay trong `api`, chạy nền.
async fn read_direct(state: AppState, session_id: Uuid, receipt_id: Uuid, image: ai::Image) {
    let llm = state.llm_for(session_id).await;
    let out = ai::receipt::extract(llm.as_ref(), image).await;
    state.log_llm(session_id, ai::receipt::ROUTE, llm.as_ref(), &out).await;
    let value = if out.fallback_used { None } else { serde_json::to_value(&out.value).ok() };
    if let Err(e) = apply_result(&state, session_id, receipt_id, value).await {
        tracing::error!(error = %e, %receipt_id, "apply receipt failed");
    }
}

async fn apply_result(state: &AppState, session_id: Uuid, receipt_id: Uuid, value: Option<Value>) -> ApiResult<()> {
    let mut tx = state.pool.begin().await?;
    let (offset,): (i64,) = store::sqlx::query_as("SELECT clock_offset_s FROM sandbox_sessions WHERE id = $1")
        .bind(session_id)
        .fetch_one(&mut *tx)
        .await?;
    store::apply_receipt(&mut tx, receipt_id, value.as_ref(), store::sim_now(offset)).await?;
    tx.commit().await?;
    Ok(())
}

type ExpenseHead = (Uuid, Uuid, String, i64, String, Option<Uuid>, String, String, Option<Uuid>, Option<String>);

/// Khoản chi trong sandbox của người gọi, người gọi là thành viên quỹ. Trả (fund_id, created_by, vai người gọi).
async fn expense_access(conn: &mut PgConnection, ctx: &Ctx, id: Uuid) -> ApiResult<(Uuid, Uuid, String)> {
    let row: Option<(Uuid, Uuid)> = store::sqlx::query_as(
        "SELECT e.fund_id, e.created_by FROM expenses e JOIN funds f ON f.id = e.fund_id
          WHERE e.id = $1 AND f.session_id = $2",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    let (fund_id, creator) = row.ok_or(ApiError::NotFound("không tìm thấy khoản chi"))?;
    let role = member_role(conn, ctx, fund_id).await.map_err(|_| ApiError::NotFound("không tìm thấy khoản chi"))?;
    Ok((fund_id, creator, role))
}

/// Màn Bill (TS §8): ảnh, món (sửa được), người có mặt, ai nhận món nào, phần chia hoặc câu hỏi lại.
async fn detail(conn: &mut PgConnection, ctx: &Ctx, id: Uuid) -> ApiResult<Value> {
    let (_, creator, role) = expense_access(conn, ctx, id).await?;
    let (fund_id, by, payer, amount, status, advanced_by, merchant, split, receipt_id, reason): ExpenseHead =
        store::sqlx::query_as(
            "SELECT fund_id, created_by, payer, amount, status, advanced_by, merchant, split, receipt_id, no_receipt_reason
               FROM expenses WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
    let receipt_state: Option<(String,)> = store::sqlx::query_as("SELECT extract_state FROM receipts WHERE id = $1")
        .bind(receipt_id)
        .fetch_optional(&mut *conn)
        .await?;
    let extra: (Option<i64>, i64, i64, i64, Option<Uuid>, bool) = store::sqlx::query_as(
        "SELECT receipt_total, vat, service, discount, duplicate_of, claims_closed_at_sim IS NOT NULL FROM expenses WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    let names = store::user_names(conn, ctx.session.id).await?;
    let name = |u: &Uuid| names.get(u).cloned().unwrap_or_default();
    let (bill, _) = store::load_bill(conn, id).await?;
    let item_rows: Vec<(Uuid, String)> =
        store::sqlx::query_as("SELECT id, name FROM expense_items WHERE expense_id = $1 ORDER BY pos, id")
            .bind(id)
            .fetch_all(&mut *conn)
            .await?;
    let item_names: HashMap<Uuid, String> = item_rows.into_iter().collect();
    let me = domain::UserId(ctx.user.0);
    let items: Vec<Value> = bill
        .items
        .iter()
        .map(|i| {
            json!({
                "id": i.id, "name": item_names.get(&i.id), "qty": i.qty, "price": i.price,
                "kind": if i.kind == domain::bill::Kind::Personal { "personal" } else { "shared" },
                "claimed_by": i.claimed.iter().map(|u| name(&u.0)).collect::<Vec<_>>(),
                "excluded": i.excluded.iter().map(|u| name(&u.0)).collect::<Vec<_>>(),
                "mine": i.claimed.contains(&me), "excluded_me": i.excluded.contains(&me),
            })
        })
        .collect();
    let members: Vec<(Uuid,)> =
        store::sqlx::query_as("SELECT user_id FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
            .bind(fund_id)
            .fetch_all(&mut *conn)
            .await?;
    let result = match domain::bill::split(
        &bill,
        if split == "items" { domain::bill::Mode::Items } else { domain::bill::Mode::Equal },
    ) {
        Ok(shares) => json!({
            "shares": shares.iter().map(|s| json!({ "user_id": s.user_id, "name": name(&s.user_id), "amount": s.amount })).collect::<Vec<_>>()
        }),
        Err(qs) => json!({
            "questions": qs.iter().map(|q| json!({ "text": store::question_text(q, &item_names), "detail": q })).collect::<Vec<_>>()
        }),
    };
    let (receipt_total, vat, service, discount, duplicate_of, claims_closed) = extra;
    let contest = contest_view(conn, id, fund_id, advanced_by, &status, ctx).await?;
    let confirm = store::bill_confirm_view(conn, id, ctx.user.0).await?;
    Ok(json!({
        "id": id, "fund_id": fund_id, "merchant": merchant, "amount": amount, "payer": payer, "status": status,
        "created_by": name(&by), "advanced_by": advanced_by.map(|u| name(&u)), "split": split,
        "receipt": receipt_id.map(|r| json!({ "id": r, "state": receipt_state.map(|s| s.0) })),
        "no_receipt_reason": reason,
        "receipt_total": receipt_total, "vat": vat, "service": service, "discount": discount,
        "items_total": domain::bill::computed_total(&bill),
        "duplicate_of": duplicate_of, "claims_closed": claims_closed,
        "items": items,
        "present": bill.present.iter().map(|u| json!({ "user_id": u.0, "name": name(&u.0) })).collect::<Vec<_>>(),
        "absent": members.iter().filter(|(m,)| !bill.present.contains(&domain::UserId(*m)))
            .map(|(m,)| json!({ "user_id": m, "name": name(m) })).collect::<Vec<_>>(),
        "me_present": bill.present.contains(&me),
        "can_edit": creator == ctx.user.0 || role == "owner" || role == "co",
        "can_cancel": creator == ctx.user.0 && status != "cancelled" && !(payer == "fund" && status == "paid"),
        "result": result,
        "contest": contest,
        "confirm": confirm,
    }))
}

/// Cửa sổ phản đối khoản ứng (BL §7.6): hạn, số người phản đối / số người có quyền bầu, người gọi bấm được không.
async fn contest_view(
    conn: &mut PgConnection,
    id: Uuid,
    fund_id: Uuid,
    advanced_by: Option<Uuid>,
    status: &str,
    ctx: &Ctx,
) -> ApiResult<Value> {
    let (until,): (Option<chrono::DateTime<chrono::Utc>>,) =
        store::sqlx::query_as("SELECT contest_until_sim FROM expenses WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    let Some(until) = until else { return Ok(Value::Null) };
    let eligible = store::eligible_voters(conn, fund_id, "expense").await?;
    let objectors: Vec<(Uuid,)> = store::sqlx::query_as("SELECT user_id FROM expense_objections WHERE expense_id = $1")
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
    let objected = objectors.iter().any(|o| o.0 == ctx.user.0);
    let open = status == "paid" && ctx.session.now() < until;
    Ok(json!({
        "until_sim": until, "open": open,
        "objections": objectors.iter().filter(|o| eligible.contains(&o.0)).count(), "eligible": eligible.len(),
        "objected": objected,
        "can_object": open && !objected && advanced_by != Some(ctx.user.0) && eligible.contains(&ctx.user.0),
    }))
}

/// `POST /expenses/:id/object`: phản đối khoản ứng trên ngưỡng trong 24h (BL §7.6).
pub async fn object(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    expense_access(&mut tx, &ctx, id).await?;
    store::object_advance(&mut tx, id, ctx.user.0, ctx.session.now()).await?;
    let out = detail(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfirmReq {
    /// `ok` | `not_mine` | `wrong`
    answer: String,
    /// Bắt buộc khi `wrong`: sai chỗ nào.
    #[serde(default)]
    note: Option<String>,
}

/// `POST /expenses/:id/confirm`: xác nhận bill (03/12): đúng / tôi không dùng / bill sai (mở phiếu cả nhóm).
pub async fn confirm(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<ConfirmReq>,
) -> ApiResult<Json<Value>> {
    let note = req.note.as_deref().map(str::trim).unwrap_or_default();
    let answer = match req.answer.as_str() {
        "ok" => store::BillAnswer::Ok,
        "not_mine" => store::BillAnswer::NotMine,
        "wrong" if note.is_empty() => return Err(bad("ghi giúp bill sai chỗ nào")),
        "wrong" if note.chars().count() > 300 => return Err(bad("lý do tối đa 300 ký tự")),
        "wrong" => store::BillAnswer::Wrong(note),
        _ => return Err(bad("answer phải là ok, not_mine hoặc wrong")),
    };
    let mut tx = state.pool.begin().await?;
    expense_access(&mut tx, &ctx, id).await?;
    store::answer_bill(&mut tx, id, ctx.user.0, answer, ctx.session.now()).await?;
    let out = detail(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok(Json(out))
}

/// `GET /expenses/:id`
pub async fn get(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    Ok(Json(detail(&mut conn, &ctx, id).await?))
}

/// `GET /funds/:id/expenses`: các khoản chi của quỹ, mới nhất trước.
pub async fn list(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    member_role(&mut conn, &ctx, fund_id).await?;
    type Row =
        (Uuid, String, i64, String, String, String, Option<String>, Option<String>, chrono::DateTime<chrono::Utc>);
    let rows: Vec<Row> = store::sqlx::query_as(
        "SELECT e.id, e.merchant, e.amount, e.payer, e.status, u.display_name, r.extract_state, e.no_receipt_reason,
                    e.created_at_sim
               FROM expenses e JOIN users u ON u.id = e.created_by LEFT JOIN receipts r ON r.id = e.receipt_id
              WHERE e.fund_id = $1 ORDER BY e.created_at_sim DESC, e.id",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|(id, merchant, amount, payer, status, by, receipt, reason, at)| {
            json!({ "id": id, "merchant": merchant, "amount": amount, "payer": payer, "status": status,
                    "created_by": by, "receipt_state": receipt, "no_receipt_reason": reason, "created_at_sim": at })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// `GET /expenses/:id/receipt`: ảnh bill, content-type là định dạng đã kiểm lúc tải lên.
pub async fn receipt(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let mut conn = state.pool.acquire().await?;
    expense_access(&mut conn, &ctx, id).await?;
    let row: Option<(String, Option<Vec<u8>>, Option<String>)> = store::sqlx::query_as(
        "SELECT r.mime, r.bytes, r.s3_key FROM receipts r JOIN expenses e ON e.receipt_id = r.id WHERE e.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    let (mime, bytes, key) = row.ok_or(ApiError::NotFound("khoản chi không có ảnh"))?;
    let bytes = match (bytes, key) {
        (Some(b), _) => b,
        (None, Some(k)) => state.receipts.get(&k).await.map_err(|e| {
            tracing::error!(error = %e, "get receipt from S3 failed");
            ApiError::Upstream("không lấy được ảnh bill")
        })?,
        (None, None) => return Err(ApiError::NotFound("khoản chi không có ảnh")),
    };
    let headers = [
        (header::CONTENT_TYPE, mime),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        (header::CACHE_CONTROL, "private, max-age=300".to_string()),
    ];
    Ok((headers, bytes).into_response())
}

/// `PUT /expenses/:id/items`: sửa tay món và phần phụ (khuôn giống kết quả đọc bill). Người gửi bill, chủ quỹ, đồng quản lý.
pub async fn edit_items(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(lines): Json<ai::receipt::Receipt>,
) -> ApiResult<Json<Value>> {
    if !lines.is_valid() {
        return Err(bad("món phải có tên, số lượng 1–99, giá không âm; tổng bill phải dương"));
    }
    let mut tx = state.pool.begin().await?;
    let (_, creator, role) = expense_access(&mut tx, &ctx, id).await?;
    if creator != ctx.user.0 && role != "owner" && role != "co" {
        return Err(ApiError::NotFound("không tìm thấy khoản chi"));
    }
    let lines = serde_json::to_value(&lines).expect("receipt serializes");
    store::set_bill_lines(&mut tx, id, &lines).await?;
    store::sqlx::query(
        "UPDATE receipts SET extract_state = 'manual' WHERE id = (SELECT receipt_id FROM expenses WHERE id = $1)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    store::mark_duplicate(&mut tx, id, ctx.session.now()).await?;
    store::recheck_threshold(&mut tx, id, ctx.session.now()).await?;
    store::announce(&mut tx, id, ctx.session.now()).await?;
    let out = detail(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimsReq {
    /// Món của tôi (món riêng tôi gọi, hoặc món chung chỉ vài người dùng).
    item_ids: Vec<Uuid>,
    /// Món tôi không dùng.
    #[serde(default)]
    excluded_item_ids: Vec<Uuid>,
    /// Tôi có mặt ở bill này.
    #[serde(default = "yes")]
    present: bool,
}

fn yes() -> bool {
    true
}

/// `POST /expenses/:id/claims`: đặt phần của chính người gọi trong bill (thay toàn bộ lựa chọn cũ).
pub async fn claims(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<ClaimsReq>,
) -> ApiResult<Json<Value>> {
    if req.item_ids.iter().any(|i| req.excluded_item_ids.contains(i)) {
        return Err(bad("một món không thể vừa của tôi vừa không dùng"));
    }
    let mut tx = state.pool.begin().await?;
    expense_access(&mut tx, &ctx, id).await?;
    let status: (String,) = store::sqlx::query_as("SELECT status FROM expenses WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if status.0 == "cancelled" {
        return Err(ApiError::Conflict("bill đã hủy"));
    }
    let all: Vec<Uuid> = req.item_ids.iter().chain(&req.excluded_item_ids).copied().collect();
    let (found,): (i64,) =
        store::sqlx::query_as("SELECT count(*) FROM expense_items WHERE expense_id = $1 AND id = ANY($2)")
            .bind(id)
            .bind(&all)
            .fetch_one(&mut *tx)
            .await?;
    if found != all.len() as i64 {
        return Err(bad("có món không thuộc bill này"));
    }
    apply_mark(&mut tx, id, &[ctx.user.0], Mark::Reset).await?;
    apply_mark(&mut tx, id, &[ctx.user.0], Mark::Claim(&req.item_ids)).await?;
    apply_mark(&mut tx, id, &[ctx.user.0], Mark::Exclude(&req.excluded_item_ids)).await?;
    apply_mark(&mut tx, id, &[ctx.user.0], if req.present { Mark::Present } else { Mark::Absent }).await?;
    let out = detail(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok(Json(out))
}

/// Một thay đổi phần tham gia bill của vài người.
pub enum Mark<'a> {
    /// Bỏ mọi món đã nhận / đã loại của họ trong bill.
    Reset,
    Claim(&'a [Uuid]),
    Exclude(&'a [Uuid]),
    Present,
    Absent,
}

/// Ghi `mark` cho `users` trong bill `expense_id` (món đã kiểm thuộc bill). Nhận món thì bỏ loại món đó, và ngược lại.
pub async fn apply_mark(conn: &mut PgConnection, expense_id: Uuid, users: &[Uuid], mark: Mark<'_>) -> ApiResult<()> {
    let q = |sql: &'static str| store::sqlx::query(sql).bind(expense_id).bind(users);
    match mark {
        Mark::Reset => {
            for table in ["item_claims", "item_exclusions"] {
                store::sqlx::query(&format!(
                    "DELETE FROM {table} WHERE user_id = ANY($2)
                        AND item_id IN (SELECT id FROM expense_items WHERE expense_id = $1)"
                ))
                .bind(expense_id)
                .bind(users)
                .execute(&mut *conn)
                .await?;
            }
        }
        Mark::Claim(items) | Mark::Exclude(items) if items.is_empty() => {}
        Mark::Claim(items) => {
            q("DELETE FROM item_exclusions WHERE user_id = ANY($2) AND item_id = ANY($3)
                  AND item_id IN (SELECT id FROM expense_items WHERE expense_id = $1)")
            .bind(items)
            .execute(&mut *conn)
            .await?;
            q("INSERT INTO item_claims (item_id, user_id)
               SELECT i.id, u FROM expense_items i, unnest($2::uuid[]) AS u WHERE i.expense_id = $1 AND i.id = ANY($3)
               ON CONFLICT DO NOTHING")
            .bind(items)
            .execute(&mut *conn)
            .await?;
        }
        Mark::Exclude(items) => {
            q("DELETE FROM item_claims WHERE user_id = ANY($2) AND item_id = ANY($3)
                  AND item_id IN (SELECT id FROM expense_items WHERE expense_id = $1)")
            .bind(items)
            .execute(&mut *conn)
            .await?;
            q("INSERT INTO item_exclusions (item_id, user_id)
               SELECT i.id, u FROM expense_items i, unnest($2::uuid[]) AS u WHERE i.expense_id = $1 AND i.id = ANY($3)
               ON CONFLICT DO NOTHING")
            .bind(items)
            .execute(&mut *conn)
            .await?;
        }
        Mark::Present => {
            q("INSERT INTO expense_present (expense_id, user_id) SELECT $1, u FROM unnest($2::uuid[]) AS u
               ON CONFLICT DO NOTHING")
            .execute(&mut *conn)
            .await?;
        }
        Mark::Absent => {
            q("DELETE FROM expense_present WHERE expense_id = $1 AND user_id = ANY($2)").execute(&mut *conn).await?;
        }
    }
    Ok(())
}

/// `POST /expenses/:id/cancel`: người gửi hủy bill (ví dụ bill trùng). Bill quỹ đã chi thì không hủy được.
pub async fn cancel(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let (_, creator, _) = expense_access(&mut tx, &ctx, id).await?;
    if creator != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy khoản chi"));
    }
    let done: Option<(Uuid,)> = store::sqlx::query_as(
        "UPDATE expenses SET status = 'cancelled'
          WHERE id = $1 AND status <> 'cancelled' AND NOT (payer = 'fund' AND status = 'paid') RETURNING id",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if done.is_none() {
        return Err(ApiError::Conflict("bill đã hủy, hoặc quỹ đã chi"));
    }
    tx.commit().await?;
    Ok(Json(json!({ "expense_id": id, "status": "cancelled" })))
}

/// Ngoại lệ chia bill nhắn trong chat (BL §7.6): agent `bill.exception` đề xuất bằng mã, code kiểm từng mã,
/// rồi trả thẻ xác nhận kèm phần chia mới; người nhắn bấm Xác nhận thì mới áp (`execute_exception`).
/// Không chắc (hoặc LLM lỗi) → hỏi lại bằng nút mở bill, không tự đoán.
pub async fn exception_from_chat(state: &AppState, ctx: &Ctx, fund_id: Uuid, text: &str) -> ApiResult<Value> {
    let mut conn = state.pool.acquire().await?;
    let members: Vec<(Uuid, String)> = store::sqlx::query_as(
        "SELECT m.user_id, u.display_name FROM fund_members m JOIN users u ON u.id = m.user_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL ORDER BY u.display_name, u.id",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let bills: Vec<(Uuid, String, chrono::DateTime<chrono::Utc>)> = store::sqlx::query_as(
        "SELECT id, merchant, created_at_sim FROM expenses WHERE fund_id = $1 AND status <> 'cancelled'
          ORDER BY created_at_sim DESC, id LIMIT 5",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    if bills.is_empty() {
        return Ok(json!({ "type": "text", "text": "Quỹ chưa có bill nào để chỉnh." }));
    }
    let bill_ids: Vec<Uuid> = bills.iter().map(|b| b.0).collect();
    let items: Vec<(Uuid, Uuid, String, i32)> = store::sqlx::query_as(
        "SELECT id, expense_id, name, qty FROM expense_items WHERE expense_id = ANY($1) ORDER BY pos, id",
    )
    .bind(&bill_ids)
    .fetch_all(&mut *conn)
    .await?;
    drop(conn);

    // Mã ngắn cho agent: u1.., b1.., b1.i1..; chỉ mã có ở đây mới được áp.
    let user_ref: HashMap<String, Uuid> =
        members.iter().enumerate().map(|(i, m)| (format!("u{}", i + 1), m.0)).collect();
    let sender = user_ref.iter().find(|(_, u)| **u == ctx.user.0).map(|(r, _)| r.clone()).unwrap_or_default();
    let mut item_ref: HashMap<String, (Uuid, Uuid, String)> = HashMap::new();
    let mut recent: Vec<ai::bill::RecentBill> = vec![];
    for (n, (id, merchant, at)) in bills.iter().enumerate() {
        let mut lines = vec![];
        for (m, (item, _, name, qty)) in items.iter().filter(|i| i.1 == *id).enumerate() {
            let r = format!("b{}.i{}", n + 1, m + 1);
            item_ref.insert(r.clone(), (*item, *id, name.clone()));
            lines.push((r, name.clone(), i64::from(*qty)));
        }
        recent.push(ai::bill::RecentBill {
            id: format!("b{}", n + 1),
            merchant: merchant.clone(),
            at: store::vn_time(*at).format("%d/%m %H:%M").to_string(),
            items: lines,
        });
    }
    let bill_ref: HashMap<String, Uuid> = bills.iter().enumerate().map(|(n, b)| (format!("b{}", n + 1), b.0)).collect();
    let refs: Vec<(String, String)> =
        members.iter().enumerate().map(|(i, m)| (format!("u{}", i + 1), m.1.clone())).collect();

    let llm = state.llm_for(ctx.session.id).await;
    let out = ai::bill::exception(llm.as_ref(), text, &sender, &refs, &recent).await;
    state.log_llm(ctx.session.id, ai::bill::ROUTE, llm.as_ref(), &out).await;

    let ask = json!({
        "type": "bill_ask",
        "text": "Mình chưa chắc bạn nói bill nào, món nào. Mở bill rồi bấm \u{201c}Của tôi\u{201d} hoặc \u{201c}Không dùng\u{201d} ở từng món nhé.",
        "bills": bills.iter().map(|(id, merchant, _)| json!({ "expense_id": id, "merchant": merchant })).collect::<Vec<_>>(),
    });
    let ex = out.value;
    if out.fallback_used || ex.ambiguous {
        return Ok(ask);
    }
    // Guard: mọi mã phải có trong đầu vào; món phải cùng một bill.
    let users: Option<Vec<Uuid>> = ex.user_ids.iter().map(|r| user_ref.get(r).copied()).collect();
    let picked: Option<Vec<&(Uuid, Uuid, String)>> = ex.item_ids.iter().map(|r| item_ref.get(r)).collect();
    let (Some(users), Some(picked)) = (users, picked) else { return Ok(ask) };
    let expense_id = match ex.expense_id.as_deref() {
        Some(r) => bill_ref.get(r).copied(),
        None => picked.first().map(|p| p.1),
    };
    let Some(expense_id) = expense_id else { return Ok(ask) };
    let needs_items = ex.effect != ai::bill::Effect::ExcludeExpense;
    if users.is_empty() || (needs_items && picked.is_empty()) || picked.iter().any(|p| p.1 != expense_id) {
        return Ok(ask);
    }
    let item_ids: Vec<Uuid> = picked.iter().map(|p| p.0).collect();
    let item_list = picked.iter().map(|p| p.2.as_str()).collect::<Vec<_>>().join(", ");
    let change = change_text(ex.effect, &item_list, &member_names(&members, &users));
    let merchant = bills.iter().find(|b| b.0 == expense_id).map(|b| b.1.clone()).unwrap_or_default();

    // Xem trước phần chia mới: áp thử trong transaction rồi bỏ, chưa lưu gì.
    let mut tx = state.pool.begin().await?;
    let preview = mark_and_split(&mut tx, expense_id, ex.effect, &users, &item_ids, &members).await?;
    tx.rollback().await?;

    let card = json!({ "merchant": merchant, "change": change, "result": preview });
    let payload = json!({
        "fund_id": fund_id,
        "expense_id": expense_id,
        "effect": ex.effect,
        "user_ids": users,
        "item_ids": item_ids,
        "raw_text": text,
    });
    let id = Uuid::new_v4();
    let mut conn = state.pool.acquire().await?;
    store::sqlx::query(
        "INSERT INTO proposals (id, session_id, user_id, intent, payload) VALUES ($1,$2,$3,'bill_exception',$4)",
    )
    .bind(id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(&payload)
    .execute(&mut *conn)
    .await?;
    let text = format!("Chỉnh bill {merchant}: {change}. Phần chia mới: {preview} Bấm Xác nhận để áp.");
    Ok(json!({
        "type": "bill_exception",
        "text": text,
        "proposal_id": id,
        "expense_id": expense_id,
        "card": card,
    }))
}

/// Tên thành viên theo mã, nối bằng dấu phẩy.
fn member_names(members: &[(Uuid, String)], ids: &[Uuid]) -> String {
    ids.iter().filter_map(|u| members.iter().find(|m| m.0 == *u).map(|m| m.1.clone())).collect::<Vec<_>>().join(", ")
}

fn change_text(effect: ai::bill::Effect, item_list: &str, names: &str) -> String {
    match effect {
        ai::bill::Effect::ClaimItems => format!("{item_list} chỉ chia cho {names}"),
        ai::bill::Effect::ExcludeItems => format!("{names} không chia {item_list}"),
        ai::bill::Effect::ExcludeExpense => format!("{names} không có mặt"),
    }
}

/// Áp ngoại lệ vào bill rồi chia lại. Trả câu phần chia ("An 100.000đ, ….") hoặc điều còn phải hỏi.
async fn mark_and_split(
    conn: &mut PgConnection,
    expense_id: Uuid,
    effect: ai::bill::Effect,
    users: &[Uuid],
    item_ids: &[Uuid],
    members: &[(Uuid, String)],
) -> ApiResult<String> {
    match effect {
        ai::bill::Effect::ClaimItems => apply_mark(conn, expense_id, users, Mark::Claim(item_ids)).await?,
        ai::bill::Effect::ExcludeItems => apply_mark(conn, expense_id, users, Mark::Exclude(item_ids)).await?,
        ai::bill::Effect::ExcludeExpense => {
            apply_mark(conn, expense_id, users, Mark::Reset).await?;
            apply_mark(conn, expense_id, users, Mark::Absent).await?;
        }
    }
    Ok(match store::split_expense(conn, expense_id).await? {
        Ok(shares) => {
            let list: Vec<String> = shares
                .iter()
                .map(|s| format!("{} {}", member_names(members, &[s.user_id]), store::fmt_vnd(s.amount)))
                .collect();
            format!("{}.", list.join(", "))
        }
        Err(qs) => {
            let item_names = store::item_names(conn, expense_id).await?;
            let asks: Vec<String> = qs.iter().map(|q| store::question_text(q, &item_names)).collect();
            format!("chưa chốt được, còn cần: {}.", asks.join("; "))
        }
    })
}

#[derive(Deserialize)]
struct ExceptionPayload {
    fund_id: Uuid,
    expense_id: Uuid,
    effect: ai::bill::Effect,
    user_ids: Vec<Uuid>,
    item_ids: Vec<Uuid>,
    raw_text: String,
}

/// Xác nhận thẻ `bill_exception` (proposal của người nhắn): kiểm lại mã với dữ liệu hiện tại, áp, chia lại,
/// báo phần mới cho người liên quan.
pub async fn execute_exception(conn: &mut PgConnection, ctx: &Ctx, payload: &Value) -> ApiResult<Uuid> {
    let p: ExceptionPayload = serde_json::from_value(payload.clone())
        .map_err(|e| ApiError::Unprocessable(format!("payload proposal hỏng: {e}")))?;
    member_role(conn, ctx, p.fund_id).await?;
    let bill: Option<(String,)> = store::sqlx::query_as(
        "SELECT merchant FROM expenses WHERE id = $1 AND fund_id = $2 AND status <> 'cancelled' FOR UPDATE",
    )
    .bind(p.expense_id)
    .bind(p.fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((merchant,)) = bill else {
        return Err(ApiError::Conflict("bill đã hủy hoặc không còn trong quỹ"));
    };
    let members: Vec<(Uuid, String)> = store::sqlx::query_as(
        "SELECT m.user_id, u.display_name FROM fund_members m JOIN users u ON u.id = m.user_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL",
    )
    .bind(p.fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let (items,): (i64,) =
        store::sqlx::query_as("SELECT count(*) FROM expense_items WHERE expense_id = $1 AND id = ANY($2)")
            .bind(p.expense_id)
            .bind(&p.item_ids)
            .fetch_one(&mut *conn)
            .await?;
    let users_ok = !p.user_ids.is_empty() && p.user_ids.iter().all(|u| members.iter().any(|m| m.0 == *u));
    if !users_ok || items != p.item_ids.len() as i64 {
        return Err(ApiError::Conflict("bill hoặc nhóm đã đổi, nhắn lại để mình chỉnh nhé"));
    }

    let all = store::item_names(conn, p.expense_id).await?;
    let names: Vec<String> = p.item_ids.iter().filter_map(|id| all.get(id).cloned()).collect();
    let change = change_text(p.effect, &names.join(", "), &member_names(&members, &p.user_ids));
    let result = mark_and_split(conn, p.expense_id, p.effect, &p.user_ids, &p.item_ids, &members).await?;
    let parsed = json!({ "user_ids": p.user_ids, "effect": p.effect, "item_ids": p.item_ids });
    store::sqlx::query(
        "INSERT INTO expense_exceptions (id, expense_id, user_id, raw_text, parsed, applied) VALUES ($1,$2,$3,$4,$5,true)",
    )
    .bind(Uuid::new_v4())
    .bind(p.expense_id)
    .bind(ctx.user.0)
    .bind(&p.raw_text)
    .bind(&parsed)
    .execute(&mut *conn)
    .await?;

    // Báo phần chia mới cho người liên quan và người nhắn (BL §7.6).
    let now = ctx.session.now();
    let card = json!({ "type": "bill", "expense_id": p.expense_id });
    // Chưa chốt được phần chia (còn câu hỏi) thì chỉ báo người nhắn.
    let shares = store::split_expense(conn, p.expense_id).await?.unwrap_or_default();
    for s in shares.iter().filter(|s| p.user_ids.contains(&s.user_id) && s.user_id != ctx.user.0) {
        let mine = s.amount;
        let u = &s.user_id;
        let msg =
            format!("Bill {merchant} đã chỉnh theo tin nhắn: {change}. Phần của bạn giờ là {}.", store::fmt_vnd(mine));
        let m = store::NewMessage {
            session_id: ctx.session.id,
            fund_id: p.fund_id,
            to_user: Some(*u),
            text: &msg,
            card: Some(card.clone()),
            draft: false,
            at_sim: now,
        };
        store::post_message(conn, m).await?;
    }
    let msg = format!("Đã chỉnh bill {merchant}: {change}. Phần chia: {result}");
    let m = store::NewMessage {
        session_id: ctx.session.id,
        fund_id: p.fund_id,
        to_user: Some(ctx.user.0),
        text: &msg,
        card: Some(card),
        draft: false,
        at_sim: now,
    };
    store::post_message(conn, m).await?;
    Ok(p.fund_id)
}

/// `POST /expenses/:id/split-equal` (03/12): bill đã chi mà chưa chia được (vd không đọc được món) → chủ quỹ hoặc người
/// gửi bill cho chia đều cho những người có mặt (không ghi ai có mặt thì cả nhóm). Gỡ chặn tất toán.
pub async fn split_equal(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let (fund_id, creator, role) = expense_access(&mut tx, &ctx, id).await?;
    if role != "owner" && creator != ctx.user.0 {
        return Err(ApiError::Unprocessable("chỉ chủ quỹ hoặc người gửi bill đổi cách chia".into()));
    }
    store::sqlx::query("UPDATE expenses SET split = 'flat' WHERE id = $1").bind(id).execute(&mut *tx).await?;
    // Đang tất toán mà số tiền từng người đổi: gửi lại bảng ngay (xóa xác nhận cũ) để không ai OK theo số liệu cũ.
    let (status,): (String,) =
        store::sqlx::query_as("SELECT status FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *tx).await?;
    if status == "confirming" {
        store::send_settlement(&mut tx, fund_id, ctx.session.now()).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "expense_id": id, "split": "flat", "resent": status == "confirming" })))
}
