//! Truy cập DB dùng chung cho `api` và `worker`.
//!
//! Skeleton dùng `sqlx::query` (kiểm tra lúc chạy) để build được mà không cần DB.
//! Khi schema ổn định, chuyển dần sang `sqlx::query!` + `cargo sqlx prepare` (`.sqlx/`).

use chrono::{DateTime, Duration, Utc};
use domain::{
    ledger::{self, LedgerError},
    vote, AccountId, Amount,
};
use sqlx::{postgres::PgPoolOptions, PgConnection, PgPool};
use uuid::Uuid;

pub use sqlx;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Money(#[from] domain::money::MoneyError),
}

pub async fn connect(database_url: &str) -> Result<PgPool, StoreError> {
    let pool = PgPoolOptions::new().max_connections(10).connect(database_url).await?;
    Ok(pool)
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}

/// Giờ hiện tại theo đồng hồ của một sandbox.
pub fn sim_now(clock_offset_s: i64) -> DateTime<Utc> {
    Utc::now() + Duration::seconds(clock_offset_s)
}

pub async fn balance(conn: &mut PgConnection, account: AccountId) -> Result<i64, StoreError> {
    let (sum,): (Option<i64>,) =
        sqlx::query_as("SELECT SUM(delta)::BIGINT FROM ledger_entries WHERE account_id = $1")
            .bind(account.0)
            .fetch_one(&mut *conn)
            .await?;
    Ok(sum.unwrap_or(0))
}

pub struct NewTransfer<'a> {
    pub session_id: Uuid,
    pub from: AccountId,
    pub to: AccountId,
    pub amount: Amount,
    pub memo: &'a str,
    pub kind: &'a str,
    pub idempotency_key: &'a str,
    pub at_sim: DateTime<Utc>,
    /// Tài khoản hệ thống (nạp tiền seed) được phép âm.
    pub skip_funds_check: bool,
}

/// Ghi một giao dịch + 2 dòng sổ cái. Gọi bên trong một DB transaction.
///
/// Idempotent theo `idempotency_key`: gọi lại trả về id của giao dịch đã có.
pub async fn execute_transfer(conn: &mut PgConnection, t: NewTransfer<'_>) -> Result<Uuid, StoreError> {
    if let Some((id,)) = sqlx::query_as::<_, (Uuid,)>("SELECT id FROM transactions WHERE idempotency_key = $1")
        .bind(t.idempotency_key)
        .fetch_optional(&mut *conn)
        .await?
    {
        return Ok(id);
    }

    let postings = ledger::transfer_postings(t.from, t.to, t.amount)?;

    // Khoá tài khoản nguồn để hai lệnh chuyển song song không cùng tiêu một số dư.
    sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .bind(t.from.0)
        .execute(&mut *conn)
        .await?;
    if !t.skip_funds_check {
        ledger::ensure_funds(balance(conn, t.from).await?, t.amount)?;
    }

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO transactions
           (id, session_id, from_account, to_account, amount, memo, kind, idempotency_key, created_at_sim)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(id)
    .bind(t.session_id)
    .bind(t.from.0)
    .bind(t.to.0)
    .bind(t.amount.vnd())
    .bind(t.memo)
    .bind(t.kind)
    .bind(t.idempotency_key)
    .bind(t.at_sim)
    .execute(&mut *conn)
    .await?;

    for p in postings {
        sqlx::query("INSERT INTO ledger_entries (tx_id, account_id, delta) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(p.account.0)
            .bind(p.delta)
            .execute(&mut *conn)
            .await?;
    }
    Ok(id)
}

pub async fn log_llm_call(
    pool: &PgPool,
    session_id: Option<Uuid>,
    route: &str,
    model: &str,
    latency_ms: u128,
    fallback_used: bool,
    error: Option<&str>,
) {
    let res = sqlx::query(
        "INSERT INTO llm_calls (session_id, route, model, latency_ms, fallback_used, error)
         VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(session_id)
    .bind(route)
    .bind(model)
    .bind(latency_ms.min(i32::MAX as u128) as i32)
    .bind(fallback_used)
    .bind(error)
    .execute(pool)
    .await;
    if let Err(e) = res {
        eprintln!("log_llm_call failed: {e}");
    }
}

/// Tiền đã được tính cho một nghĩa vụ `o`: tiền mặt chỉ tính khi người góp đã xác nhận (BL §6.3).
pub const PAID_SQL: &str = "COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.obligation_id = o.id
                                AND (p.source <> 'cash' OR p.cash_state = 'confirmed')), 0)::BIGINT";

/// Lên lịch một việc cho worker (TS §7).
pub async fn schedule_job(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Option<Uuid>,
    kind: &str,
    run_at_sim: DateTime<Utc>,
    payload: serde_json::Value,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO jobs (id, session_id, fund_id, kind, run_at_sim, payload) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(Uuid::new_v4())
        .bind(session_id)
        .bind(fund_id)
        .bind(kind)
        .bind(run_at_sim)
        .bind(payload)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub struct NewMessage<'a> {
    pub session_id: Uuid,
    pub fund_id: Uuid,
    /// `None` = tin vào nhóm.
    pub to_user: Option<Uuid>,
    pub text: &'a str,
    pub card: Option<serde_json::Value>,
    /// Dịp tang: `true` = tin nháp, chỉ gửi khi chủ quỹ duyệt (BL §6.4).
    pub draft: bool,
    pub at_sim: DateTime<Utc>,
}

/// Tin từ hệ thống (agent) vào nhóm hoặc riêng cho một người.
pub async fn post_message(conn: &mut PgConnection, m: NewMessage<'_>) -> Result<Uuid, StoreError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, fund_id, card, status, created_at_sim)
         VALUES ($1,$2,NULL,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(id)
    .bind(m.session_id)
    .bind(m.to_user)
    .bind(if m.to_user.is_some() { "system" } else { "group" })
    .bind(m.text)
    .bind(m.fund_id)
    .bind(m.card)
    .bind(if m.draft { "draft" } else { "sent" })
    .bind(m.at_sim)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

/// Mở biểu quyết: ghi vote, hẹn `vote_close`, gửi thẻ vào nhóm.
#[allow(clippy::too_many_arguments)]
pub async fn open_vote(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    subject: &str,
    subject_id: Option<Uuid>,
    proposer: Uuid,
    question: &str,
    closes_at_sim: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<Uuid, StoreError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO votes (id, fund_id, subject, subject_id, closes_at_sim, proposer_id) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(fund_id)
    .bind(subject)
    .bind(subject_id)
    .bind(closes_at_sim)
    .bind(proposer)
    .execute(&mut *conn)
    .await?;
    schedule_job(conn, session_id, Some(fund_id), "vote_close", closes_at_sim, serde_json::json!({ "vote_id": id }))
        .await?;
    let card = serde_json::json!({ "type": "vote", "vote_id": id, "subject": subject, "closes_at_sim": closes_at_sim });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: question, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(id)
}

/// Người được bầu (BL §6.5, quyết định 29/11): vote kế hoạch / điểm đến thì cả nhóm;
/// vote khác chỉ người đã góp ít nhất một phần (tiền mặt chỉ tính khi đã xác nhận). Người được tặng không bầu.
pub async fn eligible_voters(conn: &mut PgConnection, fund_id: Uuid, subject: &str) -> Result<Vec<Uuid>, StoreError> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT m.user_id FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id
            AND ($2 IN ('plan', 'destination') OR EXISTS (
                 SELECT 1 FROM payments p JOIN obligations o ON o.id = p.obligation_id
                  WHERE p.fund_id = m.fund_id AND o.user_id = m.user_id
                    AND (p.source <> 'cash' OR p.cash_state = 'confirmed')))",
    )
    .bind(fund_id)
    .bind(subject)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Đếm phiếu và đóng vote nếu đã có kết quả (sớm, hoặc khi hết hạn). Trả trạng thái mới nếu vừa đóng.
/// Gọi từ `POST /votes/:id/ballot` và việc `vote_close`; khóa dòng vote nên hai bên không đóng trùng.
/// Hệ quả của vote (lập quỹ, mua dịch vụ…) do luồng của từng `subject` làm, chưa có ở đây.
pub async fn settle_vote(conn: &mut PgConnection, vote_id: Uuid, now: DateTime<Utc>) -> Result<Option<&'static str>, StoreError> {
    type VoteRow = (Uuid, Uuid, String, DateTime<Utc>, String, Option<Uuid>);
    let row: Option<VoteRow> = sqlx::query_as(
        "SELECT v.fund_id, f.session_id, v.subject, v.closes_at_sim, v.status, v.proposer_id
           FROM votes v JOIN funds f ON f.id = v.fund_id WHERE v.id = $1 FOR UPDATE OF v",
    )
    .bind(vote_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, session_id, subject, closes_at, status, proposer)) = row else { return Ok(None) };
    if status != "open" {
        return Ok(None);
    }
    let eligible = eligible_voters(conn, fund_id, &subject).await?;
    let ballots: Vec<(Uuid, String)> = sqlx::query_as("SELECT user_id, choice FROM ballots WHERE vote_id = $1")
        .bind(vote_id)
        .fetch_all(&mut *conn)
        .await?;
    let ballots: Vec<(Uuid, vote::Choice)> = ballots
        .into_iter()
        .filter(|(u, _)| eligible.contains(u))
        .map(|(u, c)| (u, if c == "yes" { vote::Choice::Yes } else { vote::Choice::No }))
        .collect();
    let outcome = vote::tally(eligible.len(), &ballots, proposer.unwrap_or_default(), now >= closes_at);
    let (new_status, text) = match outcome {
        vote::Outcome::Open => return Ok(None),
        vote::Outcome::Passed => ("passed", "Biểu quyết đã thông qua."),
        vote::Outcome::Rejected => ("rejected", "Biểu quyết không được thông qua."),
        vote::Outcome::OwnerDecides => ("owner_decides", "Biểu quyết hòa phiếu, chủ quỹ sẽ quyết định."),
    };
    sqlx::query("UPDATE votes SET status = $2 WHERE id = $1").bind(vote_id).bind(new_status).execute(&mut *conn).await?;
    let card = serde_json::json!({ "type": "vote_result", "vote_id": vote_id, "subject": subject, "status": new_status });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(Some(new_status))
}

/// Số tiền kiểu Việt Nam: 1.250.000đ.
pub fn fmt_vnd(v: i64) -> String {
    let s = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}{out}đ", if v < 0 { "-" } else { "" })
}

/// Giờ Việt Nam (UTC+7), dùng cho giờ yên lặng và ngày hiển thị.
pub fn vn_time(t: DateTime<Utc>) -> DateTime<chrono::FixedOffset> {
    t.with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).expect("valid offset"))
}

/// Lịch nhắc quỹ một lần (BL §6.4): trước hạn 2 ngày, đúng hạn, quá hạn 2 ngày; bỏ mốc đã qua.
/// Dịp tang: chỉ một lần, không nhắc quá hạn.
pub fn one_off_remind_times(deadline: DateTime<Utc>, now: DateTime<Utc>, sensitive: bool) -> Vec<DateTime<Utc>> {
    let all = [deadline - Duration::days(2), deadline, deadline + Duration::days(2)];
    let future = all.into_iter().filter(|t| *t > now);
    if sensitive {
        future.filter(|t| *t <= deadline).take(1).collect()
    } else {
        future.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_vnd() {
        assert_eq!(fmt_vnd(920_000), "920.000đ");
        assert_eq!(fmt_vnd(13_750_000), "13.750.000đ");
        assert_eq!(fmt_vnd(500), "500đ");
        assert_eq!(fmt_vnd(-300_000), "-300.000đ");
    }

    #[test]
    fn remind_times_skip_past_and_limit_sensitive() {
        let now = Utc::now();
        assert_eq!(one_off_remind_times(now + Duration::days(7), now, false).len(), 3);
        assert_eq!(one_off_remind_times(now + Duration::days(1), now, false).len(), 2);
        let s = one_off_remind_times(now + Duration::days(7), now, true);
        assert_eq!(s, vec![now + Duration::days(5)]);
        assert_eq!(one_off_remind_times(now + Duration::days(1), now, true), vec![now + Duration::days(1)]);
    }
}
