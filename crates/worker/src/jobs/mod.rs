//! Các việc theo lịch (TS §7). Mỗi loại việc một file; `run` chọn theo `jobs.kind`.

mod bill;
mod cash;
mod lock;
mod period;
mod purchase;
mod remind;
mod settle;
mod swipe;
mod trip_remind;

use anyhow::Context;
use chrono::{DateTime, NaiveTime, Timelike, Utc};
use serde_json::Value;
use store::sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub struct Job {
    pub id: Uuid,
    pub session_id: Uuid,
    pub kind: String,
    pub run_at: DateTime<Utc>,
    pub payload: Value,
    pub now: DateTime<Utc>,
}

/// Thứ worker dùng chung cho mọi việc.
pub struct Deps {
    /// Ghi `llm_calls` ngoài transaction của việc (ghi lỗi không làm hỏng việc).
    pub pool: PgPool,
    /// Bảng DynamoDB Lambda ghi kết quả đọc bill (`RATE_LIMIT_TABLE`); `None` khi chạy local.
    pub results: Option<(aws_sdk_dynamodb::Client, String)>,
}

pub enum Next {
    Done,
    /// Chưa chạy được (giờ yên lặng): dời sang giờ này.
    Later(DateTime<Utc>),
}

pub async fn run(conn: &mut PgConnection, job: &Job, deps: &Deps) -> anyhow::Result<Next> {
    match job.kind.as_str() {
        "remind" => remind::run(conn, job).await,
        "cash_reminder" => cash::run(conn, job).await,
        "period_open" => period::run(conn, job).await,
        "progress_check" => period::progress(conn, job).await,
        "purchase_ready" => purchase::run(conn, job).await,
        "lock_check" => lock::run(conn, job).await,
        "receipt_result" => bill::result(conn, job, deps).await,
        "claim_timeout" => bill::claim_timeout(conn, job).await,
        "contest_window" => bill::contest_window(conn, job).await,
        "bill_confirm_remind" => {
            store::remind_bill_confirm(conn, uuid_field(&job.payload, "expense_id")?, job.now).await?;
            Ok(Next::Done)
        }
        "bill_confirm_timeout" => {
            store::bill_confirm_timeout(conn, uuid_field(&job.payload, "expense_id")?, job.now).await?;
            Ok(Next::Done)
        }
        "settle_confirm_timeout" => settle::run(conn, job).await,
        "allowance" => swipe::allowance(conn, job).await,
        "swipe_expire" => swipe::expire(conn, job).await,
        "trip_remind" => trip_remind::run(conn, job).await,
        "complaint_resolve" => {
            let id = uuid_field(&job.payload, "complaint_id")?;
            store::resolve_complaint(conn, id, job.now).await?;
            Ok(Next::Done)
        }
        "vote_close" => {
            let vote_id = uuid_field(&job.payload, "vote_id")?;
            store::settle_vote(conn, vote_id, job.now).await?;
            Ok(Next::Done)
        }
        other => {
            tracing::warn!(kind = other, "unknown job kind, skipped");
            Ok(Next::Done)
        }
    }
}

pub(crate) fn uuid_field(payload: &Value, key: &str) -> anyhow::Result<Uuid> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .with_context(|| format!("payload thiếu {key}"))
}

/// Giờ yên lặng 21:00–08:00 giờ Việt Nam (BL §6.4): trả về 08:00 kế tiếp nếu đang trong giờ yên lặng.
pub(crate) fn quiet_until(now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let vn = store::vn_time(now);
    let h = vn.hour();
    if (8..21).contains(&h) {
        return None;
    }
    let day = if h >= 21 { vn.date_naive().succ_opt()? } else { vn.date_naive() };
    let at = day.and_time(NaiveTime::from_hms_opt(8, 0, 0)?).and_local_timezone(*vn.offset()).single()?;
    Some(at.with_timezone(&Utc))
}

/// Sau khi tua đồng hồ, nhiều lần nhắc cùng đến hạn: chỉ gửi lần muộn nhất, bỏ các lần trước (không nhắc dồn).
pub(crate) async fn superseded(conn: &mut PgConnection, job: &Job, key: &str, value: Uuid) -> anyhow::Result<bool> {
    let later: Option<(i32,)> = store::sqlx::query_as(
        "SELECT 1 FROM jobs WHERE kind = $1 AND done_at IS NULL AND id <> $2 AND payload->>$3 = $4
            AND run_at_sim > $5 AND run_at_sim <= $6 LIMIT 1",
    )
    .bind(&job.kind)
    .bind(job.id)
    .bind(key)
    .bind(value.to_string())
    .bind(job.run_at)
    .bind(job.now)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(later.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn quiet_hours_move_to_next_8am_vietnam() {
        // 22:00 giờ VN = 15:00 UTC → 08:00 hôm sau giờ VN = 01:00 UTC hôm sau.
        let late = Utc.with_ymd_and_hms(2026, 11, 29, 15, 0, 0).unwrap();
        assert_eq!(quiet_until(late), Some(Utc.with_ymd_and_hms(2026, 11, 30, 1, 0, 0).unwrap()));
        // 06:00 giờ VN = 23:00 UTC hôm trước → 08:00 cùng ngày VN.
        let early = Utc.with_ymd_and_hms(2026, 11, 28, 23, 0, 0).unwrap();
        assert_eq!(quiet_until(early), Some(Utc.with_ymd_and_hms(2026, 11, 29, 1, 0, 0).unwrap()));
        // 10:00 giờ VN: gửi được.
        assert_eq!(quiet_until(Utc.with_ymd_and_hms(2026, 11, 29, 3, 0, 0).unwrap()), None);
    }
}
