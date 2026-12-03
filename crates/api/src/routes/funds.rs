//! Xem quỹ và góp từ ví (tech spec §6).
//!
//! Quyền xem (TS §4): ai chưa đóng chỉ chủ quỹ thấy; mã góp chỉ chính người đó thấy;
//! người khác chỉ thấy tiến độ, danh sách đã đóng và "đang hoàn thành phần góp".

use axum::{
    extract::{Path, Query, State},
    Json,
};
use domain::{
    obligation::{self, Arrangement, Status},
    AccountId, Amount,
};
use serde::Deserialize;
use serde_json::{json, Value};
use store::NewTransfer;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    routes::access::member_role,
    state::AppState,
};

pub use store::PAID_SQL;

fn arrangement(s: Option<&str>) -> Option<Arrangement> {
    match s {
        Some("installment") => Some(Arrangement::Installment),
        Some("deferred") => Some(Arrangement::Deferred),
        _ => None,
    }
}

type FundRow = (String, String, String, Uuid, Uuid, Option<chrono::DateTime<chrono::Utc>>, String);
type ObRow = (Uuid, Uuid, String, i64, Option<String>, String, i64, bool, bool);

/// `GET /funds/:id`
pub async fn get(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let fund: Option<FundRow> = store::sqlx::query_as(
        "SELECT f.title, f.occasion, f.status, f.owner_id, f.account_id, f.deadline_sim, m.role
               FROM funds f JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3
              WHERE f.id = $1 AND f.session_id = $2",
    )
    .bind(id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *conn)
    .await?;
    let (title, occasion, status, owner_id, account_id, deadline, my_role) =
        fund.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    let is_owner = owner_id == ctx.user.0;
    let balance = store::balance(&mut conn, AccountId(account_id)).await?;

    let rows: Vec<ObRow> = store::sqlx::query_as(&format!(
        "SELECT o.id, o.user_id, u.display_name, o.amount_due, o.arrangement, o.pay_code, {PAID_SQL}, pe.shortfall,
                o.due_at_sim < $2
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN users u ON u.id = o.user_id
          WHERE pe.fund_id = $1 AND o.parent_id IS NULL ORDER BY u.display_name, pe.no"
    ))
    .bind(id)
    .bind(ctx.session.now())
    .fetch_all(&mut *conn)
    .await?;

    let mut target = 0;
    let mut collected = 0;
    let mut paid_names = vec![];
    let mut in_progress = vec![];
    let mut unpaid = vec![];
    let mut mine = Value::Null;
    // (dòng của mình, còn thiếu?)
    let mut mine_id: Option<(Uuid, bool)> = None;
    let mut mine_paid = 0;
    // Tới hạn mà còn người chưa góp (không chia đợt / lùi hạn): xe trên bản đồ chờ ở trạm dừng, không nêu tên.
    let mut waiting = false;
    // Đang tất toán: kỳ góp tháng chưa đóng không còn ý nghĩa, phần của mình chỉ là khoản góp phần thiếu.
    let settling = status == "confirming" || status == "closed";
    for (ob_id, user_id, name, due, arr, pay_code, paid, shortfall, overdue) in rows {
        target += due;
        collected += paid;
        let st = obligation::status(due, paid, arrangement(arr.as_deref()));
        match st {
            Status::Paid | Status::Over => paid_names.push(json!(name)),
            Status::InProgress => in_progress.push(json!(name)),
            Status::Unpaid | Status::Partial => {
                waiting |= overdue && !settling;
                if is_owner {
                    unpaid.push(json!({ "obligation_id": ob_id, "name": name, "status": st, "remaining": due - paid }))
                }
            }
        }
        // Phần của mình: kỳ cũ nhất còn thiếu; đã đủ hết thì kỳ mới nhất (dòng xếp theo kỳ tăng dần).
        let found_owing = mine_id.is_some_and(|(_, owing)| owing);
        if user_id == ctx.user.0 && !found_owing && (shortfall || !settling) {
            mine = json!({
                "obligation_id": ob_id, "amount_due": due, "paid": paid, "status": st,
                "credit": obligation::credit(due, paid), "pay_code": pay_code, "arrangement": arr,
            });
            mine_id = Some((ob_id, paid < due));
            mine_paid = paid;
        }
    }

    // Lịch chia đợt chỉ trả cho chính người đó (TS §4).
    if let Some((ob_id, _)) = mine_id {
        let paid = mine_paid;
        let parts = installments(&mut conn, ob_id).await?;
        if !parts.is_empty() {
            mine["installments"] =
                json!(parts.iter().map(|(a, d)| json!({ "amount": a, "due_at_sim": d })).collect::<Vec<_>>());
            mine["next_installment"] =
                next_installment(&parts, paid).map_or(Value::Null, |(a, d)| json!({ "amount": a, "due_at_sim": d }));
        }
    }

    // Tiền mặt: chờ xác nhận thì chưa tính; đã xác nhận do chủ quỹ giữ, không nằm trong số dư quỹ (BL §6.3).
    let cash: Vec<(Uuid, String, i64, String)> = store::sqlx::query_as(
        "SELECT id, payer_name, amount, cash_state FROM payments
          WHERE fund_id = $1 AND source = 'cash' AND cash_state IN ('pending', 'confirmed') ORDER BY created_at_sim",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let cash_pending: Vec<Value> = cash
        .iter()
        .filter(|c| c.3 == "pending")
        .map(|c| json!({ "payment_id": c.0, "name": c.1, "amount": c.2 }))
        .collect();
    let cash_held: i64 = cash.iter().filter(|c| c.3 == "confirmed").map(|c| c.2).sum();

    let mut out = json!({
        "id": id, "title": title, "occasion": occasion, "status": status, "deadline_sim": deadline,
        "my_role": my_role, "balance": balance, "target": target, "collected": collected, "waiting": waiting,
        "paid": paid_names, "in_progress": in_progress, "mine": mine,
        "cash_pending": cash_pending, "cash_held": cash_held,
    });
    if is_owner {
        out["unpaid"] = Value::Array(unpaid);
        // Hộp "chưa rõ" + các khoản agent tự khớp (chủ quỹ gán lại được nếu sai).
        let unclear: Vec<(Uuid, i64, String, String, Option<String>)> = store::sqlx::query_as(
            "SELECT p.id, p.amount, p.memo, p.payer_name, u.display_name FROM payments p
               LEFT JOIN obligations o ON o.id = p.obligation_id LEFT JOIN users u ON u.id = o.user_id
              WHERE p.fund_id = $1 AND (p.obligation_id IS NULL OR p.match = 'ai') ORDER BY p.created_at_sim",
        )
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
        out["unclear"] = unclear
            .into_iter()
            .map(|u| json!({ "payment_id": u.0, "amount": u.1, "memo": u.2, "payer_name": u.3, "ai_matched_to": u.4 }))
            .collect();
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayReq {
    /// Client sinh một lần cho mỗi lần bấm "Góp"; gửi lại không bị trừ hai lần.
    idempotency_key: String,
    /// Góp một phần (một đợt khi đã chia đợt). Bỏ trống = góp hết phần còn thiếu.
    #[serde(default)]
    amount: Option<Amount>,
}

/// `POST /obligations/:id/pay`: góp phần còn thiếu của chính mình từ ví vào quỹ.
pub async fn pay_obligation(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<PayReq>,
) -> ApiResult<Json<Value>> {
    if req.idempotency_key.len() < 8 || req.idempotency_key.len() > 100 {
        return Err(ApiError::BadRequest("idempotency_key phải dài 8–100 ký tự".into()));
    }
    let key = format!("{}:ob:{}", ctx.session.id, req.idempotency_key);
    let mut tx = state.pool.begin().await?;

    type PayRow = (Uuid, i64, String, Uuid, String, i64, Uuid, Option<String>);
    let row: Option<PayRow> = store::sqlx::query_as(&format!(
        "SELECT o.user_id, o.amount_due, o.pay_code, f.account_id, f.status, {PAID_SQL}, f.id, o.arrangement
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN funds f ON f.id = pe.fund_id
          WHERE o.id = $1 AND f.session_id = $2 AND o.parent_id IS NULL
            AND NOT EXISTS (SELECT 1 FROM fund_members m
                             WHERE m.fund_id = f.id AND m.user_id = o.user_id AND m.left_at IS NOT NULL)
          FOR UPDATE OF o"
    ))
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (owner, due, pay_code, fund_account, fund_status, paid, fund_id, arr) =
        row.ok_or(ApiError::NotFound("không tìm thấy nghĩa vụ góp"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy nghĩa vụ góp"));
    }

    // Gửi lại cùng key: trả kết quả cũ, không chuyển thêm.
    let done: Option<(Uuid,)> = store::sqlx::query_as("SELECT id FROM transactions WHERE idempotency_key = $1")
        .bind(&key)
        .fetch_optional(&mut *tx)
        .await?;
    if done.is_none() {
        if !matches!(fund_status.as_str(), "collecting" | "spending" | "confirming") {
            return Err(ApiError::Conflict("quỹ không còn nhận góp"));
        }
        let remaining = due - paid;
        if remaining <= 0 {
            return Err(ApiError::Conflict("đã góp đủ"));
        }
        let amount = req.amount.map_or(remaining, |a| a.vnd());
        if amount > remaining {
            return Err(ApiError::Unprocessable(format!("chỉ còn thiếu {}", store::fmt_vnd(remaining))));
        }
        let tx_id = store::execute_transfer(
            &mut tx,
            NewTransfer {
                session_id: ctx.session.id,
                from: ctx.account,
                to: AccountId(fund_account),
                amount: Amount::new(amount)?,
                memo: &pay_code,
                kind: "transfer",
                idempotency_key: &key,
                at_sim: ctx.session.now(),
                skip_funds_check: false,
            },
        )
        .await?;
        store::sqlx::query(
            "INSERT INTO payments (id, fund_id, source, amount, memo, payer_user_id, tx_id, obligation_id, match,
                                   created_at_sim)
             SELECT $1, pe.fund_id, 'wallet', $2, $3, $4, $5, $6, 'code', $7
               FROM obligations o JOIN periods pe ON pe.id = o.period_id WHERE o.id = $6",
        )
        .bind(Uuid::new_v4())
        .bind(amount)
        .bind(&pay_code)
        .bind(ctx.user.0)
        .bind(tx_id)
        .bind(id)
        .bind(ctx.session.now())
        .execute(&mut *tx)
        .await?;
        store::queue_purchase_check(&mut tx, ctx.session.id, fund_id, ctx.session.now()).await?;
    }

    let (paid_now,): (i64,) = store::sqlx::query_as(&format!("SELECT {PAID_SQL} FROM obligations o WHERE o.id = $1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let balance = store::balance(&mut tx, ctx.account).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "obligation_id": id, "paid": paid_now, "status": obligation::status(due, paid_now, arrangement(arr.as_deref())),
        "balance": balance,
    })))
}

#[derive(Deserialize)]
pub struct FeedQuery {
    since: Option<chrono::DateTime<chrono::Utc>>,
}

/// `open`: thẻ chủ quỹ cần xử lý (proposal còn chờ, hạng mục chưa mua) → true; thẻ khác → NULL.
/// `vote_state`: thẻ biểu quyết → trạng thái hiện tại của phiếu (01/12: thẻ cũ luôn hiện nút như còn mở).
/// `proposal_status`: thẻ yêu cầu chủ quỹ xác nhận → pending | confirmed | cancelled (cùng lý do).
type FeedRow = (
    Uuid,
    Option<Uuid>,
    String,
    Option<Value>,
    String,
    chrono::DateTime<chrono::Utc>,
    Option<bool>,
    Option<Value>,
    Option<String>,
);

/// `GET /funds/:id/feed?since=`: tin nhóm + tin riêng của người xem + thẻ, cho polling.
/// Tin nháp (dịp tang, chờ duyệt) chỉ chủ quỹ thấy; người nhận chỉ thấy khi đã gửi.
pub async fn feed(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Query(q): Query<FeedQuery>,
) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let is_owner = member_role(&mut conn, &ctx, id).await? == "owner";
    let rows: Vec<FeedRow> = store::sqlx::query_as(
        "SELECT m.id, m.to_user, m.text, m.card, m.status, m.created_at_sim,
                CASE m.card->>'type'
                  WHEN 'proposal' THEN
                    (SELECT p.status = 'pending' FROM proposals p WHERE p.id::text = m.card->>'proposal_id')
                  -- Việc của chủ quỹ chỉ khi món chưa mua, không đang chờ nhóm biểu quyết mua, và chưa có thẻ
                  -- Mua tất cả vé gom món này (03/12: thẻ cũ vẫn hiện nút, bấm ra lỗi đang biểu quyết).
                  WHEN 'purchase_ready' THEN
                    (SELECT i.status = 'planned'
                            AND NOT EXISTS (SELECT 1 FROM votes v WHERE v.subject = 'purchase'
                                             AND v.subject_id = i.id AND v.status = 'open')
                            AND NOT EXISTS (SELECT 1 FROM proposals p WHERE p.fund_id = i.fund_id
                                             AND p.intent = 'buy_all' AND p.status = 'pending')
                       FROM plan_items i WHERE i.id::text = m.card->>'plan_item_id')
                  WHEN 'bill_confirm' THEN
                    (SELECT e.confirmed_at_sim IS NULL AND e.status <> 'cancelled'
                            AND NOT EXISTS (SELECT 1 FROM bill_confirms c WHERE c.expense_id = e.id AND c.user_id = $2)
                       FROM expenses e WHERE e.id::text = m.card->>'expense_id')
                END,
                CASE WHEN m.card->>'type' = 'vote' THEN
                  (SELECT jsonb_build_object(
                            'status', v.status, 'result', v.result,
                            'yes', (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'yes'),
                            'no', (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'no'),
                            'total', (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id),
                            'my_choice', (SELECT b.choice FROM ballots b WHERE b.vote_id = v.id AND b.user_id = $2))
                     FROM votes v WHERE v.id::text = m.card->>'vote_id')
                END,
                CASE WHEN m.card->>'type' = 'proposal' THEN
                  (SELECT p.status FROM proposals p WHERE p.id::text = m.card->>'proposal_id')
                END
           FROM messages m
          WHERE m.fund_id = $1 AND ($3::timestamptz IS NULL OR m.created_at_sim > $3)
            -- Câu người dùng gõ cho agent (`channel = 'agent'`, lưu trước khi gọi LLM) là trò chuyện riêng với agent:
            -- không đưa vào luồng tin của nhóm (01/12: hiện thành tin nhóm không tên người gửi).
            AND m.channel <> 'agent'
            AND ((m.status = 'sent' AND (m.to_user IS NULL OR m.to_user = $2)) OR (m.status = 'draft' AND $4))
          ORDER BY m.created_at_sim, m.id LIMIT 200",
    )
    .bind(id)
    .bind(ctx.user.0)
    .bind(q.since)
    .bind(is_owner)
    .fetch_all(&mut *conn)
    .await?;
    let now = ctx.session.now();
    let mut items: Vec<Value> = Vec::with_capacity(rows.len());
    for (mid, to, text, card, status, at, mut open, vote_state, proposal_status) in rows {
        // 03/12: hoạt động theo dòng thời gian — vé chiều đi khi chuyến đã bắt đầu / vé đã qua giờ chạy thì thẻ mua
        // tắt nút và ghi lý do, không còn là việc của chủ quỹ.
        let mut blocked = None;
        // Tính cho mọi thẻ mua, cả thẻ đã không còn là việc chờ vì lý do khác (03/12: thẻ vẫn sáng nút đặt).
        if card.as_ref().and_then(|c| c["type"].as_str()) == Some("purchase_ready") {
            let item = card.as_ref().and_then(|c| c["plan_item_id"].as_str()).and_then(|s| s.parse::<Uuid>().ok());
            if let Some(item) = item {
                blocked = store::purchase_blocker(&mut conn, item, now).await?;
                if blocked.is_some() {
                    open = Some(false);
                }
            }
        }
        items.push(json!({ "id": mid, "private": to.is_some(), "to_user": to, "text": text, "card": card,
                "status": status, "created_at_sim": at, "open": open, "vote_state": vote_state,
                "proposal_status": proposal_status, "blocked": blocked }));
    }
    Ok(Json(json!({ "items": items, "now_sim": ctx.session.now() })))
}

/// `POST /messages/:id/approve`: chủ quỹ duyệt tin nhắc dịp tang đang nháp, tin được gửi ngay (BL §6.4).
/// Tin không thuộc quỹ người gọi làm chủ → 404; đã gửi rồi → 409.
pub async fn approve_message(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(Uuid, String)> = store::sqlx::query_as(
        "SELECT fund_id, status FROM messages WHERE id = $1 AND session_id = $2 AND fund_id IS NOT NULL FOR UPDATE",
    )
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (fund_id, status) = row.ok_or(ApiError::NotFound("không tìm thấy tin"))?;
    if member_role(&mut tx, &ctx, fund_id).await.map_err(|_| ApiError::NotFound("không tìm thấy tin"))? != "owner" {
        return Err(ApiError::NotFound("không tìm thấy tin"));
    }
    if status != "draft" {
        return Err(ApiError::Conflict("tin đã được gửi"));
    }
    // Gửi lúc duyệt: giờ tin là giờ người nhận thấy nó.
    store::sqlx::query("UPDATE messages SET status = 'sent', approved_by = $3, created_at_sim = $2 WHERE id = $1")
        .bind(id)
        .bind(ctx.session.now())
        .bind(ctx.user.0)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "sent" })))
}

/// `GET /funds`: các quỹ người xem là thành viên, mới nhất trước.
pub async fn list(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<Value>> {
    let rows: Vec<(Uuid, String, String, String, Uuid, chrono::DateTime<chrono::Utc>)> = store::sqlx::query_as(
        "SELECT f.id, f.title, f.kind, f.status, f.owner_id, f.created_at_sim
           FROM funds f JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $2
          WHERE f.session_id = $1 ORDER BY f.created_at_sim DESC, f.id",
    )
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_all(&state.pool)
    .await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|(id, title, kind, status, owner, at)| {
            json!({ "id": id, "title": title, "kind": kind, "status": status, "is_owner": owner == ctx.user.0,
                    "created_at_sim": at })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Các đợt của một phần góp đã chia đợt: `(số tiền, hạn)`, theo hạn.
pub async fn installments(
    conn: &mut store::sqlx::PgConnection,
    parent: Uuid,
) -> ApiResult<Vec<(i64, chrono::DateTime<chrono::Utc>)>> {
    Ok(store::sqlx::query_as("SELECT amount_due, due_at_sim FROM obligations WHERE parent_id = $1 ORDER BY due_at_sim")
        .bind(parent)
        .fetch_all(&mut *conn)
        .await?)
}

/// Đợt kế tiếp chưa trả đủ: `(còn phải góp cho tới đợt đó, hạn)`. Tiền đã góp trừ dần từ đợt đầu.
pub fn next_installment(
    parts: &[(i64, chrono::DateTime<chrono::Utc>)],
    paid: i64,
) -> Option<(i64, chrono::DateTime<chrono::Utc>)> {
    let mut cumulative = 0;
    parts.iter().find_map(|(amount, due)| {
        cumulative += amount;
        (cumulative > paid).then_some((cumulative - paid, *due))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_installment_skips_paid_parts() {
        let t = chrono::Utc::now();
        let parts = [(306_000, t), (306_000, t), (308_000, t)];
        assert_eq!(next_installment(&parts, 0), Some((306_000, t)));
        assert_eq!(next_installment(&parts, 306_000), Some((306_000, t)));
        assert_eq!(next_installment(&parts, 400_000), Some((212_000, t)));
        assert_eq!(next_installment(&parts, 920_000), None);
    }
}
