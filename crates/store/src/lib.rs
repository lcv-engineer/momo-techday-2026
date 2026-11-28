//! Truy cập DB dùng chung cho `api` và `worker`.
//!
//! Skeleton dùng `sqlx::query` (kiểm tra lúc chạy) để build được mà không cần DB.
//! Khi schema ổn định, chuyển dần sang `sqlx::query!` + `cargo sqlx prepare` (`.sqlx/`).

use chrono::{DateTime, Duration, Utc};
use domain::{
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
