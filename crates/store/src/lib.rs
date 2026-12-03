//! Truy cập DB dùng chung cho `api` và `worker`.
//!
//! Skeleton dùng `sqlx::query` (kiểm tra lúc chạy) để build được mà không cần DB.
//! Khi schema ổn định, chuyển dần sang `sqlx::query!` + `cargo sqlx prepare` (`.sqlx/`).

mod bill_confirm;
mod bills;
mod buffer;
mod carry;
mod jobs;
mod leave;
mod ledger;
mod llm;
mod messages;
mod periods;
mod progress;
mod proposals;
mod purchases;
mod schedule;
mod settlement;
mod swipe;
mod tickets;
mod trip_remind;
mod votes;

use chrono::{DateTime, Duration, Utc};
use domain::ledger::LedgerError;
use sqlx::{postgres::PgPoolOptions, PgPool};

pub use bill_confirm::{
    answer_bill, apply_bill_option, bill_confirm_timeout, bill_confirm_view, open_bill_confirm, remind_bill_confirm,
    BillAnswer, BILL_CONFIRM_HOURS,
};
pub use bills::{
    announce, apply_receipt, close_claims, item_names, load_bill, mark_duplicate, object_advance, open_contest,
    pay_expense, question_text, recheck_threshold, set_bill_lines, settle_contest, split_expense, user_names,
    CLAIM_HOURS, CONTEST_HOURS,
};
pub use buffer::{
    apply_buffer, apply_package, apply_plan_change, buffer_basis, buffer_option, open_buffer_vote,
    propose_trip_fund_if_ready, refresh_buffer_vote, reject_plan_change, remaining_monthly, BUFFER_CHOICES,
    BUFFER_MAX_PCT,
};
pub use carry::{carry_into, set_carry_choice};
pub use jobs::schedule_job;
pub use leave::{apply_leave, apply_rebalance, Leave};
pub use ledger::{balance, execute_transfer, NewTransfer};
pub use llm::{log_llm_call, LlmCall};
pub use messages::{post_message, NewMessage};
pub use periods::{new_pay_code, open_trip_period, PAID_SQL};
pub use progress::progress_check;
pub use proposals::owner_proposal;
pub use purchases::{purchase_blocker, purchase_plan_item, queue_purchase_check, same_payee_24h, PURCHASE_ORDER_SQL};
pub use schedule::{
    collect_dates, fmt_vnd, one_off_remind_times, one_time_due, pay_dates, pay_phrase, period_remind_times, vn_time,
    COLLECT_DAY,
};
pub use settlement::{
    confirm_settlement, open_top_up, send_settlement, settle_fund, settlement_readiness, settlement_table,
    try_auto_settle, Payout, Row as SettlementRow, Settled, Table as SettlementTable, CONFIRM_HOURS,
};
pub use sqlx;
pub use swipe::{
    allowance, announce_allowance, approve_swipe, daily_limit, expire_swipe, find_swiper, next_morning, set_swipe,
    swipe, swiped_today, Allowance, SwipeReq, Swiped, Swiper, APPROVE_MINUTES,
};
pub use tickets::{file_complaint, issue_tickets, resolve_complaint, COMPLAINT_HOURS};
pub use trip_remind::schedule_trip_reminders;
pub use votes::{
    apply_option, eligible_voters, open_vote, open_vote_with, settle_vote, spend_vote_hours, vote_option, NewVote,
};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Money(#[from] domain::money::MoneyError),
    /// Thao tác không hợp với trạng thái hiện tại (đã mua, đã đóng...): api trả 409.
    #[error("{0}")]
    State(&'static str),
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
