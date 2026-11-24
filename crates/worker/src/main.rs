//! Worker: mỗi 5 giây lấy các vụ đến hạn (theo đồng hồ của từng sandbox) và chạy bước kế tiếp.
//!
//! Dùng `FOR UPDATE SKIP LOCKED` nên chạy nhiều worker song song vẫn an toàn.

use std::time::Duration;

use anyhow::Context;
use chrono::{DateTime, Utc};
use domain::{
    refund::{transition, RefundEvent, RefundState},
    Amount,
};
use serde_json::json;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

const TICK: Duration = Duration::from_secs(5);
const BATCH: i64 = 50;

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

type DueRow = (Uuid, String, DateTime<Utc>, i64, Uuid, Uuid, Uuid, i64, String);

async fn tick(pool: &store::sqlx::PgPool) -> anyhow::Result<usize> {
    let mut tx = pool.begin().await?;
    let due: Vec<DueRow> = store::sqlx::query_as(
        "SELECT c.id, c.state, c.next_action_at, s.clock_offset_s, s.id, ta.user_id, c.requester_id, t.amount, c.verify_code
           FROM refund_cases c
           JOIN transactions t ON t.id = c.original_tx_id
           JOIN accounts ta ON ta.id = t.to_account
           JOIN sandbox_sessions s ON s.id = t.session_id
          WHERE c.next_action_at IS NOT NULL
            AND c.next_action_at <= now() + make_interval(secs => s.clock_offset_s::double precision)
          ORDER BY c.next_action_at
          LIMIT $1
          FOR UPDATE OF c SKIP LOCKED",
    )
    .bind(BATCH)
    .fetch_all(&mut *tx)
    .await?;

    let n = due.len();
    for (case_id, state, due_at, offset, session_id, receiver, requester, amount, code) in due {
        let Some(state) = RefundState::parse(&state) else {
            tracing::warn!(%case_id, %state, "unknown state, skipping");
            continue;
        };
        let event = if state == RefundState::Declined { RefundEvent::Escalate } else { RefundEvent::ReminderDue };
        let next = match transition(state, event) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!(%case_id, error = %e, "no scheduled transition; clearing next_action_at");
                store::sqlx::query("UPDATE refund_cases SET next_action_at = NULL WHERE id = $1")
                    .bind(case_id)
                    .execute(&mut *tx)
                    .await?;
                continue;
            }
        };
        // Mốc tiếp theo tính từ mốc vừa đến hạn, không tính từ lúc worker chạy.
        let next_at = next.next_action_after_hours().map(|h| due_at + chrono::Duration::hours(h));
        store::sqlx::query("UPDATE refund_cases SET state = $2, next_action_at = $3 WHERE id = $1")
            .bind(case_id)
            .bind(next.as_str())
            .bind(next_at)
            .execute(&mut *tx)
            .await?;
        store::append_case_event(&mut tx, case_id, next.as_str(), &json!({"event": event, "scheduled_for": due_at}), due_at).await?;

        let amount = Amount::new(amount)?;
        let now_sim = store::sim_now(offset);
        // TODO(P2): soạn lời nhắc bằng route `recovery.draft`; hồ sơ bằng `dossier.compose`.
        let notice = match next {
            RefundState::Reminded1 => Some((receiver, format!(
                "Nhắc nhẹ: yêu cầu hoàn trả {amount} (mã {code}) vẫn đang chờ bạn. Bấm \"Hoàn tiền\" nếu đúng là chuyển nhầm, hoặc từ chối kèm lý do."
            ))),
            RefundState::Reminded2 => Some((receiver, format!(
                "Yêu cầu hoàn trả {amount} (mã {code}) đã được gửi kèm dấu thời gian từ 3 ngày trước. Bạn vẫn có thể hoàn tiền hoặc từ chối kèm lý do."
            ))),
            RefundState::Escalated => Some((requester, format!(
                "Người nhận chưa hoàn {amount}. Hồ sơ đã sẵn sàng để bạn xem lại và gửi cho bộ phận hỗ trợ."
            ))),
            _ => None,
        };
        if let Some((to_user, text)) = notice {
            store::sqlx::query(
                "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, case_id, created_at_sim)
                 VALUES ($1,$2,NULL,$3,'system',$4,$5,$6)",
            )
            .bind(Uuid::new_v4())
            .bind(session_id)
            .bind(to_user)
            .bind(text)
            .bind(case_id)
            .bind(now_sim)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(n)
}
