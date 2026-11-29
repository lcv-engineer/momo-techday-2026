//! Worker: mỗi 5 giây chạy các việc đến hạn theo đồng hồ của từng sandbox (TS §7).
//!
//! Mỗi việc là một dòng `jobs`, lấy bằng `FOR UPDATE SKIP LOCKED` nên chạy nhiều worker không xử lý trùng.
//! Mỗi việc chạy trong transaction riêng: lỗi một việc không chặn việc khác.

use std::time::Duration;

use anyhow::Context;
use chrono::{DateTime, NaiveTime, Timelike, Utc};
use serde_json::{json, Value};
use store::{
    fmt_vnd,
    sqlx::{PgConnection, PgPool},
    NewMessage,
};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

const TICK: Duration = Duration::from_secs(5);
/// Tối đa số việc mỗi nhịp, để một sandbox vừa tua 3 tháng không chiếm cả nhịp.
const MAX_PER_TICK: usize = 200;
/// Nhắc xác nhận tiền mặt tối đa 2 lần (BL §6.3, §13).
const MAX_CASH_REMINDERS: i32 = 2;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .json()
        .init();
    let database_url = std::env::var("DATABASE_URL").context("thiếu DATABASE_URL")?;
    let pool = store::connect(&database_url).await?;
    store::migrate(&pool).await?;
    tracing::info!("worker started");

    let mut interval = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            _ = interval.tick() => {
                match tick(&pool).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(processed = n, "tick"),
                    Err(e) => tracing::error!(error = %e, "tick failed"),
                }
            }
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    Ok(())
}

struct Job {
    id: Uuid,
    session_id: Uuid,
    kind: String,
    run_at: DateTime<Utc>,
    payload: Value,
    now: DateTime<Utc>,
}

enum Next {
    Done,
    /// Chưa chạy được (giờ yên lặng): dời sang giờ này.
    Later(DateTime<Utc>),
}

async fn tick(pool: &PgPool) -> anyhow::Result<usize> {
    let mut processed = 0;
    while processed < MAX_PER_TICK {
        let mut tx = pool.begin().await?;
        let row: Option<(Uuid, Uuid, String, DateTime<Utc>, Value, i64)> = store::sqlx::query_as(
            "SELECT j.id, j.session_id, j.kind, j.run_at_sim, j.payload, s.clock_offset_s
               FROM jobs j JOIN sandbox_sessions s ON s.id = j.session_id
              WHERE j.done_at IS NULL AND s.expires_at > now()
                AND j.run_at_sim <= now() + make_interval(secs => s.clock_offset_s)
              ORDER BY j.run_at_sim
              LIMIT 1
              FOR UPDATE OF j SKIP LOCKED",
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, session_id, kind, run_at, payload, offset)) = row else { break };
        let job = Job { id, session_id, kind, run_at, payload, now: store::sim_now(offset) };
        match run(&mut tx, &job).await {
            Ok(next) => {
                match next {
                    Next::Done => store::sqlx::query("UPDATE jobs SET done_at = now() WHERE id = $1").bind(id),
                    Next::Later(at) => {
                        store::sqlx::query("UPDATE jobs SET run_at_sim = $2 WHERE id = $1").bind(id).bind(at)
                    }
                }
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            Err(e) => {
                tx.rollback().await?;
                // shortcut: lỗi thì thử lại sau 10 phút theo giờ sandbox, không giới hạn số lần; thêm cột attempts nếu cần.
                tracing::error!(job = %id, kind = %job.kind, error = %e, "job failed");
                store::sqlx::query("UPDATE jobs SET run_at_sim = run_at_sim + interval '10 minutes' WHERE id = $1")
                    .bind(id)
                    .execute(pool)
                    .await?;
            }
        }
        processed += 1;
    }
    Ok(processed)
}

async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    match job.kind.as_str() {
        "remind" => remind(conn, job).await,
        "cash_reminder" => cash_reminder(conn, job).await,
        "period_open" => period_open(conn, job).await,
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

fn uuid_field(payload: &Value, key: &str) -> anyhow::Result<Uuid> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .with_context(|| format!("payload thiếu {key}"))
}

/// Giờ yên lặng 21:00–08:00 giờ Việt Nam (BL §6.4): trả về 08:00 kế tiếp nếu đang trong giờ yên lặng.
fn quiet_until(now: DateTime<Utc>) -> Option<DateTime<Utc>> {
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
async fn superseded(conn: &mut PgConnection, job: &Job, key: &str, value: Uuid) -> anyhow::Result<bool> {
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

type RemindRow = (Uuid, i64, DateTime<Utc>, i64, Uuid, String, String, String);

/// `remind`: nhắc riêng người chưa góp đủ (BL §6.4). Người đã đủ không bao giờ bị nhắc. Dịp tang: tin nháp.
async fn remind(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let ob_id = uuid_field(&job.payload, "obligation_id")?;
    if superseded(conn, job, "obligation_id", ob_id).await? {
        return Ok(Next::Done);
    }
    let row: Option<RemindRow> = store::sqlx::query_as(&format!(
        "SELECT o.user_id, o.amount_due, o.due_at_sim, {}, f.id, f.title, f.occasion, f.status
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN funds f ON f.id = pe.fund_id
          WHERE o.id = $1",
        store::PAID_SQL
    ))
    .bind(ob_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((user_id, due, due_at, paid, fund_id, title, occasion, status)) = row else { return Ok(Next::Done) };
    if (status != "collecting" && status != "spending") || paid >= due {
        return Ok(Next::Done);
    }
    if let Some(at) = quiet_until(job.now) {
        return Ok(Next::Later(at));
    }
    let remaining = due - paid;
    let stage = match job.run_at.cmp(&due_at) {
        std::cmp::Ordering::Less => Stage::Before,
        std::cmp::Ordering::Equal => Stage::OnDay,
        std::cmp::Ordering::Greater => Stage::After,
    };
    let deadline = store::vn_time(due_at).format("%d/%m").to_string();
    let text = remind_text(&occasion, stage, &title, &fmt_vnd(remaining), &deadline);
    let card = json!({ "type": "remind", "obligation_id": ob_id, "remaining": remaining, "due_at_sim": due_at,
                       "actions": ["pay", "need_time"] });
    store::post_message(
        conn,
        NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: Some(user_id),
            text: &text,
            card: Some(card),
            draft: occasion == "sensitive",
            at_sim: job.now,
        },
    )
    .await?;
    Ok(Next::Done)
}

#[derive(Clone, Copy)]
enum Stage {
    Before,
    OnDay,
    After,
}

/// Câu mẫu nhắc góp: 3 dịp × 3 mốc (TS §5, câu mẫu của `remind.compose`).
/// shortcut: câu nháp tạm của mảng Code; thay bằng 9 câu mẫu đã duyệt của mảng dữ liệu (lịch 29/11).
fn remind_text(occasion: &str, stage: Stage, title: &str, amount: &str, deadline: &str) -> String {
    let q = format!("\u{201c}{title}\u{201d}");
    match (occasion, stage) {
        ("sensitive", _) => {
            format!("Quỹ {q}: nếu bạn muốn chung tay, phần góp là {amount}, trước ngày {deadline}. Cảm ơn bạn.")
        }
        ("happy", Stage::Before) => {
            format!("Quỹ {q} đang chờ phần của bạn: {amount}, hạn {deadline}. Góp một chạm ở nút dưới nhé!")
        }
        ("happy", Stage::OnDay) => format!("Hôm nay là hạn góp quỹ {q} rồi. Phần của bạn còn {amount} nhé!"),
        ("happy", Stage::After) => {
            format!("Quỹ {q} đã qua hạn {deadline}. Bạn còn {amount}; nếu cần thêm thời gian, bấm nút bên dưới nhé.")
        }
        (_, Stage::Before) => format!("Nhắc bạn: phần góp quỹ {q} là {amount}, hạn {deadline}."),
        (_, Stage::OnDay) => format!("Hôm nay ({deadline}) là hạn góp quỹ {q}. Phần của bạn còn {amount}."),
        (_, Stage::After) => format!(
            "Quỹ {q} đã qua hạn {deadline}. Phần của bạn còn {amount}. Cần thêm thời gian thì bấm nút bên dưới."
        ),
    }
}

/// `cash_reminder`: nhắc người góp xác nhận tiền mặt, tối đa 2 lần. Không bao giờ tự tính khoản chưa xác nhận.
async fn cash_reminder(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let payment_id = uuid_field(&job.payload, "payment_id")?;
    if superseded(conn, job, "payment_id", payment_id).await? {
        return Ok(Next::Done);
    }
    type CashRow = (Uuid, Option<Uuid>, Option<String>, i32, i64, String);
    let row: Option<CashRow> = store::sqlx::query_as(
        "SELECT p.fund_id, p.payer_user_id, p.cash_state, p.cash_reminders, p.amount, f.title
           FROM payments p JOIN funds f ON f.id = p.fund_id WHERE p.id = $1 FOR UPDATE OF p",
    )
    .bind(payment_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, Some(payer), state, sent, amount, title)) = row else { return Ok(Next::Done) };
    if state.as_deref() != Some("pending") || sent >= MAX_CASH_REMINDERS {
        return Ok(Next::Done);
    }
    if let Some(at) = quiet_until(job.now) {
        return Ok(Next::Later(at));
    }
    let text = format!(
        "Nhắc bạn: chủ quỹ đã ghi bạn đưa {} tiền mặt cho quỹ \u{201c}{title}\u{201d}. Bạn xác nhận giúp để khoản này được tính nhé.",
        fmt_vnd(amount)
    );
    let card = json!({ "type": "cash_confirm", "payment_id": payment_id, "amount": amount });
    store::post_message(
        conn,
        NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: Some(payer),
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: job.now,
        },
    )
    .await?;
    store::sqlx::query("UPDATE payments SET cash_reminders = cash_reminders + 1 WHERE id = $1")
        .bind(payment_id)
        .execute(&mut *conn)
        .await?;
    Ok(Next::Done)
}

/// `period_open` (BL §7.2): mở kỳ góp kế tiếp của quỹ du lịch, trừ tín dụng, lên lịch nhắc;
/// rồi hẹn mở kỳ sau nữa nếu ngày góp kế tiếp còn trước hạn chốt.
async fn period_open(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    let no = job.payload.get("no").and_then(Value::as_i64).context("payload thiếu no")? as i32;
    let monthly = job.payload.get("monthly").and_then(Value::as_i64).context("payload thiếu monthly")?;
    let due: DateTime<Utc> = job
        .payload
        .get("due_at")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .context("payload thiếu due_at")?;
    let row: Option<(String, Option<DateTime<Utc>>)> =
        store::sqlx::query_as("SELECT status, deadline_sim FROM funds WHERE id = $1 FOR UPDATE")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((status, Some(lock))) = row else { return Ok(Next::Done) };
    if status != "collecting" {
        return Ok(Next::Done);
    }
    store::open_trip_period(conn, job.session_id, fund_id, no, due, monthly, job.now).await?;
    if let Some(next) = store::collect_dates(due, lock).first() {
        let payload = json!({ "fund_id": fund_id, "no": no + 1, "due_at": next, "monthly": monthly });
        store::schedule_job(conn, job.session_id, Some(fund_id), "period_open", due, payload).await?;
    }
    Ok(Next::Done)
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
