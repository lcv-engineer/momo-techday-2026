//! Quẹt chung từ quỹ và ngân sách sống (BL §7.6, D10; quyết định 30/11).
//!
//! - Chỉ khi chuyến đang đi và Quỹ minh bạch bật; chủ quỹ bật cho từng thành viên, mỗi người một mã quẹt (QR).
//! - Chỉ trả cho điểm bán giả lập (`merchants`). Hạn mức mỗi người mỗi ngày, mặc định = ngân sách sống.
//! - Vượt ngưỡng biểu quyết (cộng dồn cùng quán 24h) → cả nhóm biểu quyết như bill quỹ trả.
//!   Vượt hạn mức ngày → một thành viên khác duyệt trong 15 phút, không thì tự hủy.
//! - Mỗi giao dịch hiện ngay trong nhóm (`pay_expense` báo nhóm).

use chrono::{DateTime, Duration, NaiveTime, Utc};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    balance, fmt_vnd, new_pay_code, open_vote, pay_expense, post_message, same_payee_24h, schedule_job,
    spend_vote_hours, vn_time, NewMessage, StoreError,
};
use domain::{threshold, AccountId};

/// Khoản quẹt vượt hạn mức chờ duyệt tối đa 15 phút giờ giả lập.
pub const APPROVE_MINUTES: i64 = 15;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Allowance {
    pub per_person: i64,
    pub days_left: i64,
    /// Dự toán còn lại của các hạng mục chi tại chỗ (không đặt trước trên ví, không tính dự phòng)
    /// trừ số đã chi từ lúc bắt đầu đi (không tính khoản mua hạng mục đặt trước).
    pub remaining: i64,
}

/// 00:00 giờ Việt Nam của ngày chứa `t`.
fn vn_day_start(t: DateTime<Utc>) -> DateTime<Utc> {
    let vn = vn_time(t);
    let start = vn.date_naive().and_time(NaiveTime::MIN);
    start.and_local_timezone(*vn.offset()).single().expect("fixed offset").with_timezone(&Utc)
}

/// 07:00 giờ Việt Nam kế tiếp sau `t` (TS §7 `allowance`).
pub fn next_morning(t: DateTime<Utc>) -> DateTime<Utc> {
    let seven = vn_day_start(t) + Duration::hours(7);
    if seven > t {
        seven
    } else {
        seven + Duration::days(1)
    }
}

/// Ngân sách sống hôm nay; `None` khi chuyến không ở pha đang đi.
pub async fn allowance(
    conn: &mut PgConnection,
    fund_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<Allowance>, StoreError> {
    let row: Option<(String, i32, Option<DateTime<Utc>>)> =
        sqlx::query_as("SELECT phase, days, traveling_at_sim FROM trips WHERE fund_id = $1")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((phase, days, Some(since))) = row else { return Ok(None) };
    if phase != "traveling" {
        return Ok(None);
    }
    let elapsed = (vn_time(now).date_naive() - vn_time(since).date_naive()).num_days();
    // Quá số ngày dự kiến mà chưa về: coi hôm nay là ngày cuối.
    let days_left = (i64::from(days) - elapsed).max(1);
    let (planned, spent, people): (i64, i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT COALESCE(SUM(est_amount), 0)::BIGINT FROM plan_items
             WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NULL AND category <> 'buffer'),
           (SELECT COALESCE(SUM(amount), 0)::BIGINT FROM expenses
             WHERE fund_id = $1 AND status = 'paid' AND plan_item_id IS NULL AND created_at_sim >= $2),
           (SELECT COUNT(*) FROM fund_members m JOIN funds f ON f.id = m.fund_id
             WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id)",
    )
    .bind(fund_id)
    .bind(since)
    .fetch_one(&mut *conn)
    .await?;
    let remaining = planned - spent;
    Ok(Some(Allowance {
        per_person: domain::allowance::daily(remaining, days_left, people),
        days_left,
        remaining: remaining.max(0),
    }))
}

/// Phần của thành viên trong các khoản đã quẹt hôm nay (giờ Việt Nam), chỉ khoản đã trả.
/// Khoản chung chỉ tính phần chia đều của người quẹt (`domain::allowance::swiper_share`).
pub async fn swiped_today(
    conn: &mut PgConnection,
    fund_id: Uuid,
    user: Uuid,
    now: DateTime<Utc>,
) -> Result<i64, StoreError> {
    let (sum,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(CEIL(e.amount::NUMERIC / GREATEST(
                  (SELECT COUNT(*) FROM expense_present p WHERE p.expense_id = e.id), 1))), 0)::BIGINT
           FROM expenses e
          WHERE e.fund_id = $1 AND e.created_by = $2 AND e.swipe AND e.status = 'paid' AND e.created_at_sim >= $3",
    )
    .bind(fund_id)
    .bind(user)
    .bind(vn_day_start(now))
    .fetch_one(&mut *conn)
    .await?;
    Ok(sum)
}

/// Hạn mức hôm nay: chủ quỹ đặt riêng, không thì bằng ngân sách sống (0 khi chưa đi).
pub async fn daily_limit(
    conn: &mut PgConnection,
    fund_id: Uuid,
    set: Option<i64>,
    now: DateTime<Utc>,
) -> Result<i64, StoreError> {
    match set {
        Some(l) => Ok(l),
        None => Ok(allowance(conn, fund_id, now).await?.map_or(0, |a| a.per_person)),
    }
}

/// Chủ quỹ bật / tắt quẹt chung cho một thành viên. Bật thì tạo mã quẹt (giữ mã cũ nếu đã có); tắt thì bỏ mã.
pub async fn set_swipe(
    conn: &mut PgConnection,
    fund_id: Uuid,
    user: Uuid,
    enabled: bool,
    limit: Option<i64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE fund_members SET spend_enabled = $3, daily_limit = $4,
                swipe_code = CASE WHEN $3 THEN COALESCE(swipe_code, $5) ELSE NULL END
          WHERE fund_id = $1 AND user_id = $2 AND left_at IS NULL
         RETURNING (SELECT session_id FROM funds WHERE id = $1)",
    )
    .bind(fund_id)
    .bind(user)
    .bind(enabled)
    .bind(limit)
    .bind(new_pay_code())
    .fetch_optional(&mut *conn)
    .await?;
    let (session_id,) = row.ok_or(StoreError::State("không phải thành viên quỹ"))?;
    let text = match (enabled, limit) {
        (true, Some(l)) => format!(
            "Chủ quỹ bật cho bạn quẹt chung từ quỹ khi đang đi, hạn mức {}/ngày. Mã quẹt ở tab Đang đi.",
            fmt_vnd(l)
        ),
        (true, None) => "Chủ quỹ bật cho bạn quẹt chung từ quỹ khi đang đi, hạn mức mỗi ngày bằng ngân sách sống. Mã quẹt ở tab Đang đi.".into(),
        (false, _) => "Chủ quỹ đã tắt quẹt chung từ quỹ của bạn.".into(),
    };
    let m = NewMessage { session_id, fund_id, to_user: Some(user), text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(())
}

/// Thành viên cầm mã quẹt.
pub struct Swiper {
    pub fund_id: Uuid,
    pub session_id: Uuid,
    pub clock_offset_s: i64,
    pub user_id: Uuid,
    pub name: String,
    pub fund_title: String,
    pub fund_status: String,
    pub transparent: bool,
    pub vote_pct: i32,
    pub vote_abs: i64,
    pub account: Uuid,
    pub phase: String,
    pub limit: Option<i64>,
    pub destination: String,
}

type SwiperRow = (Uuid, Uuid, i64, Uuid, String, String, String, bool, i32, i64, Uuid, String, Option<i64>, String);

/// Tìm theo mã quẹt (đang bật, sandbox còn hạn). `lock` khóa dòng quỹ để hai lần quẹt không cùng vượt hạn mức.
pub async fn find_swiper(conn: &mut PgConnection, code: &str, lock: bool) -> Result<Option<Swiper>, StoreError> {
    let sql = format!(
        "SELECT f.id, f.session_id, s.clock_offset_s, m.user_id, u.display_name, f.title, f.status, f.transparent,
                f.vote_pct, f.vote_abs, f.account_id, t.phase, m.daily_limit, COALESCE(t.destination, '')
           FROM fund_members m
           JOIN funds f ON f.id = m.fund_id
           JOIN trips t ON t.fund_id = f.id
           JOIN sandbox_sessions s ON s.id = f.session_id
           JOIN users u ON u.id = m.user_id
          WHERE m.swipe_code = $1 AND m.spend_enabled AND m.left_at IS NULL AND s.expires_at > now()
          {}",
        if lock { "FOR UPDATE OF f" } else { "" }
    );
    let row: Option<SwiperRow> = sqlx::query_as(&sql).bind(code).fetch_optional(&mut *conn).await?;
    Ok(row.map(|r| Swiper {
        fund_id: r.0,
        session_id: r.1,
        clock_offset_s: r.2,
        user_id: r.3,
        name: r.4,
        fund_title: r.5,
        fund_status: r.6,
        transparent: r.7,
        vote_pct: r.8,
        vote_abs: r.9,
        account: r.10,
        phase: r.11,
        limit: r.12,
        destination: r.13,
    }))
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Swiped {
    Paid {
        expense_id: Uuid,
    },
    /// Vượt hạn mức ngày: chờ một thành viên khác duyệt đến `until`.
    AwaitingApproval {
        expense_id: Uuid,
        until: DateTime<Utc>,
    },
    /// Vượt ngưỡng biểu quyết: cả nhóm bầu.
    Voting {
        expense_id: Uuid,
        vote_id: Uuid,
    },
    /// Khoản đã có (gửi lại cùng khóa): trạng thái hiện tại của khoản chi.
    Existing {
        expense_id: Uuid,
        expense_status: String,
    },
}

pub struct SwipeReq<'a> {
    pub merchant_id: Uuid,
    pub amount: i64,
    /// `true` = của riêng người quẹt; `false` = chung cả nhóm (chia đều người có mặt).
    pub mine: bool,
    pub key: &'a str,
}

/// Quẹt từ quỹ tại một điểm bán. Gọi trong transaction, sau `find_swiper(.., lock = true)`.
pub async fn swipe(
    conn: &mut PgConnection,
    s: &Swiper,
    req: SwipeReq<'_>,
    now: DateTime<Utc>,
) -> Result<Swiped, StoreError> {
    let swipe_key = format!("{}:swipe:{}:{}", s.session_id, s.user_id, req.key);
    let existing: Option<(Uuid, String)> = sqlx::query_as("SELECT id, status FROM expenses WHERE swipe_key = $1")
        .bind(&swipe_key)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some((expense_id, expense_status)) = existing {
        return Ok(Swiped::Existing { expense_id, expense_status });
    }
    if s.phase != "traveling" {
        return Err(StoreError::State("chỉ quẹt chung được khi đang đi"));
    }
    if !s.transparent {
        return Err(StoreError::State("quẹt chung chỉ dùng khi Quỹ minh bạch bật"));
    }
    if s.fund_status != "collecting" && s.fund_status != "spending" {
        return Err(StoreError::State("quỹ không nhận khoản chi"));
    }
    let merchant: Option<(String, String)> = sqlx::query_as("SELECT name, category FROM merchants WHERE id = $1")
        .bind(req.merchant_id)
        .fetch_optional(&mut *conn)
        .await?;
    let (merchant, category) = merchant.ok_or(StoreError::State("không tìm thấy điểm bán"))?;
    let bal = balance(conn, AccountId(s.account)).await?;
    if bal < req.amount {
        return Err(StoreError::State("quỹ không đủ tiền cho khoản này"));
    }

    let expense_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO expenses (id, fund_id, created_by, payer, amount, category, merchant, no_receipt_reason,
                               split, status, swipe, swipe_key, created_at_sim)
         VALUES ($1,$2,$3,'fund',$4,$5,$6,'giao dịch quẹt từ quỹ là biên nhận','equal','draft',true,$7,$8)",
    )
    .bind(expense_id)
    .bind(s.fund_id)
    .bind(s.user_id)
    .bind(req.amount)
    .bind(&category)
    .bind(&merchant)
    .bind(&swipe_key)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    // Của riêng: chỉ người quẹt chịu. Chung: cả nhóm có mặt, sửa được như bill.
    let present = sqlx::query(
        "INSERT INTO expense_present (expense_id, user_id)
         SELECT $1, m.user_id FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $2 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id
            AND (NOT $3 OR m.user_id = $4)",
    )
    .bind(expense_id)
    .bind(s.fund_id)
    .bind(req.mine)
    .bind(s.user_id)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    let share = domain::allowance::swiper_share(req.amount, present as i64);

    let amount_text = fmt_vnd(req.amount);
    let same = same_payee_24h(conn, s.fund_id, &merchant, now).await?;
    if threshold::needs_vote(req.amount, bal, i64::from(s.vote_pct), s.vote_abs, same) {
        sqlx::query("UPDATE expenses SET status = 'voting' WHERE id = $1").bind(expense_id).execute(&mut *conn).await?;
        let question = format!(
            "{} muốn quẹt {amount_text} từ quỹ tại {merchant}. Khoản này vượt ngưỡng nên cả nhóm biểu quyết.",
            s.name
        );
        let closes = now + Duration::hours(spend_vote_hours(conn, s.fund_id).await?);
        let vote_id =
            open_vote(conn, s.session_id, s.fund_id, "expense", Some(expense_id), s.user_id, &question, closes, now)
                .await?;
        return Ok(Swiped::Voting { expense_id, vote_id });
    }

    let limit = daily_limit(conn, s.fund_id, s.limit, now).await?;
    let used = swiped_today(conn, s.fund_id, s.user_id, now).await?;
    if used + share > limit {
        let until = now + Duration::minutes(APPROVE_MINUTES);
        sqlx::query("UPDATE expenses SET approve_until_sim = $2 WHERE id = $1")
            .bind(expense_id)
            .bind(until)
            .execute(&mut *conn)
            .await?;
        schedule_job(conn, s.session_id, Some(s.fund_id), "swipe_expire", until, json!({ "expense_id": expense_id }))
            .await?;
        let text = format!(
            "{} muốn quẹt {amount_text} từ quỹ tại {merchant} (phần của mình {}), vượt hạn mức hôm nay {} (đã dùng {}). \
             Một thành viên khác bấm Duyệt trong {APPROVE_MINUTES} phút, không thì khoản này tự hủy.",
            s.name,
            fmt_vnd(share),
            fmt_vnd(limit),
            fmt_vnd(used)
        );
        let card = json!({ "type": "swipe_approve", "expense_id": expense_id, "by": s.user_id, "until": until });
        let m = NewMessage {
            session_id: s.session_id,
            fund_id: s.fund_id,
            to_user: None,
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
        return Ok(Swiped::AwaitingApproval { expense_id, until });
    }
    pay_expense(conn, expense_id, now).await?;
    Ok(Swiped::Paid { expense_id })
}

type ApproveRow = (Uuid, Uuid, bool, String, Option<DateTime<Utc>>, bool);

/// Một thành viên khác (không phải người quẹt) duyệt khoản quẹt vượt hạn mức. Trả về fund_id.
pub async fn approve_swipe(
    conn: &mut PgConnection,
    expense_id: Uuid,
    session_id: Uuid,
    approver: Uuid,
    now: DateTime<Utc>,
) -> Result<Uuid, StoreError> {
    let row: Option<ApproveRow> = sqlx::query_as(
        "SELECT e.fund_id, e.created_by, e.swipe, e.status, e.approve_until_sim,
                EXISTS (SELECT 1 FROM fund_members m WHERE m.fund_id = e.fund_id AND m.user_id = $3 AND m.left_at IS NULL)
           FROM expenses e JOIN funds f ON f.id = e.fund_id
          WHERE e.id = $1 AND f.session_id = $2 FOR UPDATE OF e",
    )
    .bind(expense_id)
    .bind(session_id)
    .bind(approver)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, by, swipe, status, Some(until), member)) = row else {
        return Err(StoreError::State("không có khoản quẹt chờ duyệt"));
    };
    if !member || !swipe {
        return Err(StoreError::State("không có khoản quẹt chờ duyệt"));
    }
    if by == approver {
        return Err(StoreError::State("người quẹt không tự duyệt được, cần một thành viên khác"));
    }
    if status != "draft" || now > until {
        return Err(StoreError::State("khoản quẹt đã xử lý hoặc đã quá hạn duyệt"));
    }
    pay_expense(conn, expense_id, now).await?;
    Ok(fund_id)
}

/// Hết 15 phút chưa ai duyệt: hủy, không trừ tiền, báo riêng người quẹt (worker `swipe_expire`).
pub async fn expire_swipe(conn: &mut PgConnection, expense_id: Uuid, now: DateTime<Utc>) -> Result<(), StoreError> {
    let row: Option<(Uuid, Uuid, Uuid, i64, String)> = sqlx::query_as(
        "UPDATE expenses e SET status = 'cancelled' FROM funds f
          WHERE e.id = $1 AND f.id = e.fund_id AND e.swipe AND e.status = 'draft' AND e.approve_until_sim <= $2
         RETURNING f.session_id, e.fund_id, e.created_by, e.amount, e.merchant",
    )
    .bind(expense_id)
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((session_id, fund_id, by, amount, merchant)) = row else { return Ok(()) };
    let text = format!(
        "Khoản quẹt {} tại {merchant} chưa ai duyệt trong {APPROVE_MINUTES} phút nên đã hủy, quỹ không bị trừ.",
        fmt_vnd(amount)
    );
    let m = NewMessage { session_id, fund_id, to_user: Some(by), text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(())
}

/// Báo ngân sách sống cho nhóm (worker `allowance`, và ngay khi bắt đầu đi). Trả về `false` khi không còn đang đi.
pub async fn announce_allowance(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let Some(a) = allowance(conn, fund_id, now).await? else { return Ok(false) };
    let text = format!(
        "Ngân sách sống hôm nay: mỗi người còn tiêu được {}. Dự toán ăn chơi còn {} cho {} ngày.",
        fmt_vnd(a.per_person),
        fmt_vnd(a.remaining),
        a.days_left
    );
    let card = json!({ "type": "allowance", "per_person": a.per_person, "days_left": a.days_left });
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_morning_is_7am_vietnam() {
        // 06:00 VN (23:00 UTC hôm trước) → 07:00 VN cùng ngày.
        let t: DateTime<Utc> = "2026-12-03T23:00:00Z".parse().unwrap();
        assert_eq!(next_morning(t), "2026-12-04T00:00:00Z".parse::<DateTime<Utc>>().unwrap());
        // 07:00 VN đúng giờ → sáng hôm sau.
        let t: DateTime<Utc> = "2026-12-04T00:00:00Z".parse().unwrap();
        assert_eq!(next_morning(t), "2026-12-05T00:00:00Z".parse::<DateTime<Utc>>().unwrap());
        // 15:00 VN → 07:00 hôm sau.
        let t: DateTime<Utc> = "2026-12-04T08:00:00Z".parse().unwrap();
        assert_eq!(next_morning(t), "2026-12-05T00:00:00Z".parse::<DateTime<Utc>>().unwrap());
    }
}
