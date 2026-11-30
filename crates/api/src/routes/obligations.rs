//! "Tôi cần thêm thời gian" (BL §8.3): chỉ chính người góp mở, chỉ lưu lựa chọn, không lưu lý do.
//!
//! Quyết định 30/11: chia 2 hoặc 3 đợt cách nhau 7 ngày; lùi hạn 14 ngày. Đợt cuối và hạn mới không quá hạn chốt.
//! Chia đợt: dòng gốc giữ số phải góp và nhận tiền; mỗi đợt là một dòng con (`parent_id`) chỉ để lên lịch nhắc.

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use domain::installment;
use serde::Deserialize;
use serde_json::{json, Value};
use store::sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

const INSTALLMENT_GAP_DAYS: i64 = 7;
const DEFER_DAYS: i64 = 14;
/// Ví Trả Sau giả lập (quyết định 30/11): phí 0đ, trả lại trong 30 ngày. Không phải biểu phí MoMo (BL V3 chưa xác nhận).
pub const BNPL_FEE: i64 = 0;
pub const BNPL_DAYS: i64 = 30;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum NeedTimeOption {
    Installment,
    Defer,
    /// Ví Trả Sau (giả lập): trả đủ phần còn thiếu vào quỹ ngay; chỉ người đó biết (BL §8.3).
    Bnpl,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeedTimeReq {
    option: NeedTimeOption,
    /// Số đợt khi chia đợt: 2 hoặc 3.
    #[serde(default)]
    parts: Option<u32>,
}

type ObRow = (Uuid, i64, i64, Option<String>, DateTime<Utc>, Uuid, String, Option<DateTime<Utc>>, String, Uuid);

/// `POST /obligations/:id/need-time`
pub async fn need_time(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
    Json(req): Json<NeedTimeReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<ObRow> = store::sqlx::query_as(&format!(
        "SELECT o.user_id, o.amount_due, {}, o.arrangement, o.due_at_sim, f.id, f.status, f.deadline_sim,
                f.occasion, f.account_id
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN funds f ON f.id = pe.fund_id
          WHERE o.id = $1 AND f.session_id = $2 AND o.parent_id IS NULL FOR UPDATE OF o",
        store::PAID_SQL
    ))
    .bind(id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (owner, due, paid, arrangement, due_at, fund_id, fund_status, lock, occasion, fund_account) =
        row.ok_or(ApiError::NotFound("không tìm thấy phần góp"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy phần góp"));
    }
    if fund_status != "collecting" {
        return Err(ApiError::Conflict("quỹ không còn nhận góp"));
    }
    if matches!(req.option, NeedTimeOption::Bnpl) && occasion == "sensitive" {
        return Err(ApiError::Conflict("dịp này chỉ chia đợt hoặc lùi hạn"));
    }
    if arrangement.is_some() {
        return Err(ApiError::Conflict("phần góp này đã chia đợt hoặc lùi hạn"));
    }
    let remaining = due - paid;
    if remaining <= 0 {
        return Err(ApiError::Conflict("đã góp đủ"));
    }
    let now = ctx.session.now();
    let lock = lock.unwrap_or(due_at).max(due_at);

    // Lịch nhắc cũ của phần góp này không còn đúng.
    store::sqlx::query(
        "UPDATE jobs SET done_at = now() WHERE kind = 'remind' AND done_at IS NULL AND payload->>'obligation_id' = $1",
    )
    .bind(id.to_string())
    .execute(&mut *tx)
    .await?;

    let out = match req.option {
        NeedTimeOption::Installment => {
            let parts = req.parts.unwrap_or(2);
            let amounts = installment::split(remaining, parts)
                .ok_or(ApiError::BadRequest("chia 2 hoặc 3 đợt, phần còn thiếu ít nhất 2.000đ".into()))?;
            let schedule = installment_schedule(&mut tx, &ctx, fund_id, id, &amounts, now, lock).await?;
            store::sqlx::query("UPDATE obligations SET arrangement = 'installment' WHERE id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            json!({ "arrangement": "installment", "installments": schedule })
        }
        NeedTimeOption::Defer => {
            let new_due = (due_at + Duration::days(DEFER_DAYS)).min(lock);
            if new_due <= due_at {
                return Err(ApiError::Unprocessable("hạn đã sát hạn chốt, không lùi thêm được".into()));
            }
            store::sqlx::query("UPDATE obligations SET arrangement = 'deferred', due_at_sim = $2 WHERE id = $1")
                .bind(id)
                .bind(new_due)
                .execute(&mut *tx)
                .await?;
            schedule_reminders(&mut tx, &ctx, fund_id, id, new_due, now).await?;
            json!({ "arrangement": "deferred", "due_at_sim": new_due })
        }
        NeedTimeOption::Bnpl => {
            let (provider,): (Uuid,) =
                store::sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
                    .bind(ctx.session.id)
                    .fetch_one(&mut *tx)
                    .await?;
            let tx_id = store::execute_transfer(
                &mut tx,
                store::NewTransfer {
                    session_id: ctx.session.id,
                    from: domain::AccountId(provider),
                    to: domain::AccountId(fund_account),
                    amount: domain::Amount::new(remaining)?,
                    memo: "Ví Trả Sau (giả lập)",
                    kind: "topup",
                    idempotency_key: &format!("{}:bnpl:{id}", ctx.session.id),
                    at_sim: now,
                    skip_funds_check: true,
                },
            )
            .await?;
            // Nguồn `bnpl_sim` chỉ người đó thấy; báo cáo chung gộp vào "ví" (BL §8.3: không ai biết ai dùng Ví Trả Sau).
            store::sqlx::query(
                "INSERT INTO payments (id, fund_id, source, amount, memo, tx_id, obligation_id, match, created_at_sim)
                 VALUES ($1,$2,'bnpl_sim',$3,'',$4,$5,'code',$6)",
            )
            .bind(Uuid::new_v4())
            .bind(fund_id)
            .bind(remaining)
            .bind(tx_id)
            .bind(id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            let repay_by = now + Duration::days(BNPL_DAYS);
            let text = format!(
                "Ví Trả Sau (giả lập) đã góp {} vào quỹ thay bạn. Bạn trả lại {} trước {}, phí {} (giả lập, không phải biểu phí MoMo). Chỉ bạn thấy tin này.",
                store::fmt_vnd(remaining),
                store::fmt_vnd(remaining + BNPL_FEE),
                store::vn_time(repay_by).format("%d/%m/%Y"),
                store::fmt_vnd(BNPL_FEE)
            );
            let m = store::NewMessage {
                session_id: ctx.session.id,
                fund_id,
                to_user: Some(owner),
                text: &text,
                card: None,
                draft: false,
                at_sim: now,
            };
            store::post_message(&mut tx, m).await?;
            store::queue_purchase_check(&mut tx, ctx.session.id, fund_id, now).await?;
            json!({ "arrangement": "bnpl", "amount": remaining, "fee": BNPL_FEE, "repay_by": repay_by })
        }
    };
    tx.commit().await?;
    Ok(Json(out))
}

/// Tạo các dòng đợt (cách nhau 7 ngày từ hôm nay, không quá hạn chốt) và lịch nhắc từng đợt.
async fn installment_schedule(
    conn: &mut PgConnection,
    ctx: &Ctx,
    fund_id: Uuid,
    parent: Uuid,
    amounts: &[i64],
    now: DateTime<Utc>,
    lock: DateTime<Utc>,
) -> ApiResult<Vec<Value>> {
    let mut out = vec![];
    for (i, amount) in amounts.iter().enumerate() {
        let due = (now + Duration::days(INSTALLMENT_GAP_DAYS * (i as i64 + 1))).min(lock);
        let child = Uuid::new_v4();
        store::sqlx::query(
            "INSERT INTO obligations (id, period_id, user_id, amount_due, due_at_sim, pay_code, arrangement, parent_id)
             SELECT $1, period_id, user_id, $2, $3, $4, 'installment', id FROM obligations WHERE id = $5",
        )
        .bind(child)
        .bind(amount)
        .bind(due)
        .bind(store::new_pay_code())
        .bind(parent)
        .execute(&mut *conn)
        .await?;
        schedule_reminders(conn, ctx, fund_id, child, due, now).await?;
        out.push(json!({ "amount": amount, "due_at_sim": due }));
    }
    Ok(out)
}

/// Nhắc trước 2 ngày, đúng hạn, quá 3 ngày (BL §7.2); bỏ mốc đã qua.
async fn schedule_reminders(
    conn: &mut PgConnection,
    ctx: &Ctx,
    fund_id: Uuid,
    obligation_id: Uuid,
    due: DateTime<Utc>,
    now: DateTime<Utc>,
) -> ApiResult<()> {
    for (i, at) in store::period_remind_times(due, now).into_iter().enumerate() {
        let payload = json!({ "obligation_id": obligation_id, "n": i + 1 });
        store::schedule_job(conn, ctx.session.id, Some(fund_id), "remind", at, payload).await?;
    }
    Ok(())
}
