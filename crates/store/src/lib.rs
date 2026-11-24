//! Truy cập DB dùng chung cho `api` và `worker`.
//!
//! Skeleton dùng `sqlx::query` (kiểm tra lúc chạy) để build được mà không cần DB.
//! Khi schema ổn định, chuyển dần sang `sqlx::query!` + `cargo sqlx prepare` (`.sqlx/`).

use chrono::{DateTime, Duration, Utc};
use domain::{
    evidence,
    guardian::PastTransfer,
    ledger::{self, LedgerError},
    AccountId, Amount,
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
    pub refund_of: Option<Uuid>,
    pub idempotency_key: &'a str,
    pub precheck_id: Option<Uuid>,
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
           (id, session_id, from_account, to_account, amount, memo, kind, refund_of_tx_id,
            idempotency_key, precheck_id, created_at_sim)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(id)
    .bind(t.session_id)
    .bind(t.from.0)
    .bind(t.to.0)
    .bind(t.amount.vnd())
    .bind(t.memo)
    .bind(t.kind)
    .bind(t.refund_of)
    .bind(t.idempotency_key)
    .bind(t.precheck_id)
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

/// Lịch sử chuyển đi của một tài khoản, cho Hộ Vệ.
pub async fn outgoing_history(
    conn: &mut PgConnection,
    from: AccountId,
    now_sim: DateTime<Utc>,
) -> Result<Vec<PastTransfer>, StoreError> {
    let rows: Vec<(Uuid, String, String, i64, DateTime<Utc>)> = sqlx::query_as(
        "SELECT t.to_account, a.number, COALESCE(c.alias, a.holder_name), t.amount, t.created_at_sim
           FROM transactions t
           JOIN accounts a ON a.id = t.to_account
           JOIN accounts me ON me.id = t.from_account
           LEFT JOIN contacts c ON c.account_id = t.to_account AND c.owner_user_id = me.user_id
          WHERE t.from_account = $1 AND t.kind = 'transfer'
          ORDER BY t.created_at_sim DESC
          LIMIT 500",
    )
    .bind(from.0)
    .fetch_all(&mut *conn)
    .await?;

    rows.into_iter()
        .map(|(to, number, name, amount, at)| -> Result<PastTransfer, StoreError> {
            Ok(PastTransfer {
                to_account: AccountId(to),
                to_account_number: number,
                to_name: name,
                amount: Amount::new(amount)?,
                minutes_ago: (now_sim - at).num_minutes(),
            })
        })
        .collect()
}

/// Thêm một event vào chuỗi bằng chứng của vụ việc. Gọi bên trong một DB transaction
/// đã khoá dòng `refund_cases` tương ứng (để hai event không cùng lấy một `prev_hash`).
pub async fn append_case_event(
    conn: &mut PgConnection,
    case_id: Uuid,
    event_type: &str,
    payload: &serde_json::Value,
    at_sim: DateTime<Utc>,
) -> Result<String, StoreError> {
    let prev: Option<(String,)> =
        sqlx::query_as("SELECT hash FROM case_events WHERE case_id = $1 ORDER BY id DESC LIMIT 1")
            .bind(case_id)
            .fetch_optional(&mut *conn)
            .await?;
    let prev_hash = prev.map(|(h,)| h).unwrap_or_else(|| evidence::GENESIS.to_string());
    let payload_json = payload.to_string();
    let at_real = Utc::now().to_rfc3339();
    let hash = evidence::chain_hash(&prev_hash, event_type, &payload_json, &at_real);
    sqlx::query(
        "INSERT INTO case_events (case_id, type, payload, at_sim, at_real, prev_hash, hash)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(case_id)
    .bind(event_type)
    .bind(&payload_json)
    .bind(at_sim)
    .bind(&at_real)
    .bind(&prev_hash)
    .bind(&hash)
    .execute(&mut *conn)
    .await?;
    Ok(hash)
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
