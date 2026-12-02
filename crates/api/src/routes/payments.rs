//! Tiền vào quỹ ngoài ví: chuyển khoản ngân hàng giả lập, tiền mặt có xác nhận, gán khoản "chưa rõ"
//! (BL §6.3, TS §6).

use axum::{
    extract::{Path, State},
    Json,
};
use domain::{reconcile, AccountId, Amount};
use serde::Deserialize;
use serde_json::{json, Value};
use store::{fmt_vnd, sqlx::PgConnection, NewMessage, NewTransfer};
use uuid::Uuid;

use crate::{
    ctx::{Ctx, Session},
    error::{ApiError, ApiResult},
    routes::{access::member_role, funds::PAID_SQL},
    state::AppState,
};

/// Nhắc người góp xác nhận tiền mặt 24h và 48h sau khi ghi, tối đa 2 lần (BL §6.3, §13).
const CASH_REMIND_HOURS: [i64; 2] = [24, 48];

struct Fund {
    owner_id: Uuid,
    account_id: Uuid,
    status: String,
    title: String,
}

async fn fund_in_session(conn: &mut PgConnection, fund_id: Uuid, session_id: Uuid) -> ApiResult<Fund> {
    let row: Option<(Uuid, Uuid, String, String)> = store::sqlx::query_as(
        "SELECT owner_id, account_id, status, title FROM funds WHERE id = $1 AND session_id = $2",
    )
    .bind(fund_id)
    .bind(session_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (owner_id, account_id, status, title) = row.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    Ok(Fund { owner_id, account_id, status, title })
}

fn ensure_collecting(f: &Fund) -> ApiResult<()> {
    if f.status == "collecting" || f.status == "spending" {
        Ok(())
    } else {
        Err(ApiError::Conflict("quỹ không còn nhận góp"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankTransferReq {
    fund_id: Uuid,
    #[serde(default)]
    memo: String,
    amount: Amount,
    #[serde(default)]
    payer_name: String,
}

/// `POST /sim/bank-transfer`: bảng điều khiển giả lập một chuyển khoản ngân hàng vào tài khoản quỹ.
/// Khớp theo mã góp trong nội dung (bước 1); không có mã thì vào hộp "chưa rõ" của chủ quỹ.
/// Mỗi lần gọi là một khoản tiền mới, để thử được cả chuyển trùng (thành tín dụng).
pub async fn sim_bank_transfer(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<BankTransferReq>,
) -> ApiResult<Json<Value>> {
    if req.memo.chars().count() > 500 {
        return Err(ApiError::BadRequest("nội dung chuyển khoản tối đa 500 ký tự".into()));
    }
    let payer_name: String = req.payer_name.trim().chars().take(100).collect();
    let mut tx = state.pool.begin().await?;
    let fund = fund_in_session(&mut tx, req.fund_id, session.id).await?;
    ensure_collecting(&fund)?;

    let obligations: Vec<(Uuid, String)> = store::sqlx::query_as(
        "SELECT o.id, o.pay_code FROM obligations o JOIN periods pe ON pe.id = o.period_id
          WHERE pe.fund_id = $1 AND o.parent_id IS NULL",
    )
    .bind(req.fund_id)
    .fetch_all(&mut *tx)
    .await?;
    let codes: Vec<String> = obligations.iter().map(|o| o.1.clone()).collect();
    let obligation_id = reconcile::match_by_code(&req.memo, &codes)
        .and_then(|code| obligations.iter().find(|o| o.1 == code))
        .map(|o| o.0);
    // Không có mã: agent đoán theo tên người chuyển / nội dung (`reconcile.match`); chỉ khớp khi chắc chắn.
    let ai_match = match obligation_id {
        Some(_) => None,
        None => ai_guess(&state, &mut tx, session.id, req.fund_id, &req.memo, &payer_name, req.amount.vnd()).await?,
    };
    let obligation_id = obligation_id.or(ai_match.as_ref().map(|m| m.0));
    let match_kind = match (&ai_match, obligation_id) {
        (Some(_), _) => "ai",
        (None, Some(_)) => "code",
        _ => "none",
    };

    let (bank,): (Uuid,) =
        store::sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
            .bind(session.id)
            .fetch_one(&mut *tx)
            .await?;
    let now = session.now();
    let key = format!("{}:bank:{}", session.id, Uuid::new_v4());
    let tx_id = store::execute_transfer(
        &mut tx,
        NewTransfer {
            session_id: session.id,
            from: AccountId(bank),
            to: AccountId(fund.account_id),
            amount: req.amount,
            memo: &req.memo,
            kind: "topup",
            idempotency_key: &key,
            at_sim: now,
            skip_funds_check: true,
        },
    )
    .await?;
    let payment_id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO payments (id, fund_id, source, amount, memo, payer_name, tx_id, obligation_id, match, created_at_sim)
         VALUES ($1,$2,'bank_qr',$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(payment_id)
    .bind(req.fund_id)
    .bind(req.amount.vnd())
    .bind(&req.memo)
    .bind(&payer_name)
    .bind(tx_id)
    .bind(obligation_id)
    .bind(match_kind)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    store::queue_purchase_check(&mut tx, session.id, req.fund_id, now).await?;
    if let Some((_, name)) = &ai_match {
        let text = format!(
            "Agent khớp khoản {} (người chuyển “{}”, nội dung “{}”) vào phần góp của {name}. Sai thì gán lại ở tab Quỹ.",
            fmt_vnd(req.amount.vnd()),
            payer_name,
            req.memo
        );
        let m = NewMessage {
            session_id: session.id,
            fund_id: req.fund_id,
            to_user: Some(fund.owner_id),
            text: &text,
            card: None,
            draft: false,
            at_sim: now,
        };
        store::post_message(&mut tx, m).await?;
    }
    if obligation_id.is_none() {
        let text = format!(
            "Có khoản {} chưa rõ của ai vào quỹ \u{201c}{}\u{201d}. Bạn gán giúp nhé.",
            fmt_vnd(req.amount.vnd()),
            fund.title
        );
        let card = json!({ "type": "unclear_payment", "payment_id": payment_id, "amount": req.amount.vnd(),
                           "memo": req.memo, "payer_name": payer_name });
        store::post_message(
            &mut tx,
            NewMessage {
                session_id: session.id,
                fund_id: req.fund_id,
                to_user: Some(fund.owner_id),
                text: &text,
                card: Some(card),
                draft: false,
                at_sim: now,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({
        "payment_id": payment_id, "matched": obligation_id.is_some(), "obligation_id": obligation_id, "match": match_kind,
    })))
}

/// Gọi `reconcile.match` với các khoản góp còn thiếu của quỹ. Trả (nghĩa vụ, tên thành viên) khi agent chắc chắn.
async fn ai_guess(
    state: &AppState,
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    memo: &str,
    payer_name: &str,
    amount: i64,
) -> ApiResult<Option<(Uuid, String)>> {
    let sql = format!(
        "SELECT o.id, u.display_name, (o.amount_due - {PAID_SQL}) FROM obligations o
           JOIN periods pe ON pe.id = o.period_id JOIN users u ON u.id = o.user_id
          WHERE pe.fund_id = $1 AND o.parent_id IS NULL AND o.amount_due > {PAID_SQL}
          ORDER BY pe.no, u.display_name"
    );
    let rows: Vec<(Uuid, String, i64)> = store::sqlx::query_as(&sql).bind(fund_id).fetch_all(&mut *conn).await?;
    if rows.is_empty() || (memo.trim().is_empty() && payer_name.is_empty()) {
        return Ok(None);
    }
    let cands: Vec<ai::reconcile::Candidate> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| ai::reconcile::Candidate { id: format!("c{}", i + 1), name: r.1.clone(), remaining: r.2 })
        .collect();
    let llm = state.llm_for(session_id).await;
    let out = ai::reconcile::match_payment(llm.as_ref(), memo, payer_name, amount, &cands).await;
    state.log_llm(session_id, ai::reconcile::ROUTE, llm.as_ref(), &out).await;
    Ok(out
        .value
        .accepted(&cands)
        .and_then(|c| cands.iter().position(|x| x.id == c.id))
        .map(|i| (rows[i].0, rows[i].1.clone())))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashReq {
    user_id: Uuid,
    amount: Amount,
}

/// `POST /funds/:id/cash`: chủ quỹ hoặc đồng quản lý ghi "X đưa tiền mặt". Chưa tính cho tới khi X xác nhận.
pub async fn record_cash(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<CashReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let fund = fund_in_session(&mut tx, fund_id, ctx.session.id).await?;
    if member_role(&mut tx, &ctx, fund_id).await? == "member" {
        return Err(ApiError::Unprocessable("chỉ chủ quỹ hoặc đồng quản lý được ghi tiền mặt".into()));
    }
    ensure_collecting(&fund)?;
    if req.user_id == ctx.user.0 {
        return Err(ApiError::BadRequest("không tự ghi tiền mặt cho chính mình".into()));
    }
    // Phần góp ở kỳ mới nhất của người đó.
    let ob: Option<(Uuid, String)> = store::sqlx::query_as(
        "SELECT o.id, u.display_name FROM obligations o JOIN periods pe ON pe.id = o.period_id
           JOIN users u ON u.id = o.user_id
          WHERE pe.fund_id = $1 AND o.user_id = $2 AND o.parent_id IS NULL ORDER BY pe.no DESC, o.due_at_sim DESC LIMIT 1",
    )
    .bind(fund_id)
    .bind(req.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (obligation_id, name) = ob.ok_or(ApiError::BadRequest("người này không có phần góp trong quỹ".into()))?;

    let now = ctx.session.now();
    let payment_id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO payments (id, fund_id, source, amount, payer_name, payer_user_id, obligation_id, match,
                               cash_state, created_at_sim)
         VALUES ($1,$2,'cash',$3,$4,$5,$6,'manual','pending',$7)",
    )
    .bind(payment_id)
    .bind(fund_id)
    .bind(req.amount.vnd())
    .bind(&name)
    .bind(req.user_id)
    .bind(obligation_id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let text = format!(
        "Chủ quỹ ghi bạn đã đưa {} tiền mặt cho quỹ \u{201c}{}\u{201d}. Khoản này chỉ được tính khi bạn xác nhận.",
        fmt_vnd(req.amount.vnd()),
        fund.title
    );
    let card = json!({ "type": "cash_confirm", "payment_id": payment_id, "amount": req.amount.vnd() });
    store::post_message(
        &mut tx,
        NewMessage {
            session_id: ctx.session.id,
            fund_id,
            to_user: Some(req.user_id),
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: now,
        },
    )
    .await?;
    for h in CASH_REMIND_HOURS {
        let at = now + chrono::Duration::hours(h);
        store::schedule_job(
            &mut tx,
            ctx.session.id,
            Some(fund_id),
            "cash_reminder",
            at,
            json!({ "payment_id": payment_id }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "payment_id": payment_id, "cash_state": "pending" })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashConfirmReq {
    ok: bool,
}

/// `POST /payments/:id/cash-confirm`: chỉ chính người góp. `ok = false` thì không tính và báo chủ quỹ.
pub async fn cash_confirm(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<CashConfirmReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    type CashRow = (Uuid, Option<Uuid>, Option<String>, i64, Uuid, String);
    let row: Option<CashRow> = store::sqlx::query_as(
        "SELECT p.fund_id, p.payer_user_id, p.cash_state, p.amount, f.owner_id, f.title
           FROM payments p JOIN funds f ON f.id = p.fund_id
          WHERE p.id = $1 AND p.source = 'cash' AND f.session_id = $2 FOR UPDATE OF p",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, payer, cash_state, amount, owner_id, title) =
        row.ok_or(ApiError::NotFound("không tìm thấy khoản tiền mặt"))?;
    if payer != Some(ctx.user.0) {
        return Err(ApiError::NotFound("không tìm thấy khoản tiền mặt"));
    }
    if cash_state.as_deref() != Some("pending") {
        return Err(ApiError::Conflict("khoản tiền mặt đã được xác nhận hoặc từ chối"));
    }
    let new_state = if req.ok { "confirmed" } else { "disputed" };
    store::sqlx::query("UPDATE payments SET cash_state = $2 WHERE id = $1")
        .bind(id)
        .bind(new_state)
        .execute(&mut *tx)
        .await?;
    if !req.ok {
        let text = format!(
            "Khoản tiền mặt {} ghi cho quỹ \u{201c}{}\u{201d} bị người góp báo không đúng, nên chưa được tính.",
            fmt_vnd(amount),
            title
        );
        let card = json!({ "type": "cash_disputed", "payment_id": id, "amount": amount });
        store::post_message(
            &mut tx,
            NewMessage {
                session_id: ctx.session.id,
                fund_id,
                to_user: Some(owner_id),
                text: &text,
                card: Some(card),
                draft: false,
                at_sim: ctx.session.now(),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "payment_id": id, "cash_state": new_state })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignReq {
    obligation_id: Uuid,
}

/// `POST /payments/:id/assign`: chủ quỹ gán khoản "chưa rõ" cho một phần góp của chính quỹ đó.
pub async fn assign(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<AssignReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(Uuid, Option<Uuid>, Uuid)> = store::sqlx::query_as(
        "SELECT p.fund_id, p.obligation_id, f.owner_id FROM payments p JOIN funds f ON f.id = p.fund_id
          WHERE p.id = $1 AND f.session_id = $2 FOR UPDATE OF p",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, current, owner_id) = row.ok_or(ApiError::NotFound("không tìm thấy khoản tiền"))?;
    if owner_id != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy khoản tiền"));
    }
    // Agent khớp (`match = ai`) thì chủ quỹ gán lại được; khớp theo mã hay đã gán tay thì không.
    let (kind,): (String,) =
        store::sqlx::query_as("SELECT match FROM payments WHERE id = $1").bind(id).fetch_one(&mut *tx).await?;
    if current.is_some() && kind != "ai" {
        return Err(ApiError::Conflict("khoản tiền đã được gán"));
    }
    let ok: Option<(Uuid,)> = store::sqlx::query_as(
        "SELECT o.id FROM obligations o JOIN periods pe ON pe.id = o.period_id
          WHERE o.id = $1 AND pe.fund_id = $2 AND o.parent_id IS NULL",
    )
    .bind(req.obligation_id)
    .bind(fund_id)
    .fetch_optional(&mut *tx)
    .await?;
    ok.ok_or(ApiError::BadRequest("phần góp không thuộc quỹ này".into()))?;
    store::sqlx::query("UPDATE payments SET obligation_id = $2, match = 'manual' WHERE id = $1")
        .bind(id)
        .bind(req.obligation_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "payment_id": id, "obligation_id": req.obligation_id, "match": "manual" })))
}
