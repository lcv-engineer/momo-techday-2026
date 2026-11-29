//! `remind`: nhắc riêng người chưa góp đủ (BL §6.4, §7.2).

use chrono::{DateTime, Utc};
use serde_json::json;
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use super::{quiet_until, superseded, uuid_field, Job, Next};

type RemindRow = (Uuid, i64, DateTime<Utc>, i64, Uuid, String, String, String);

/// `remind`: nhắc riêng người chưa góp đủ (BL §6.4). Người đã đủ không bao giờ bị nhắc. Dịp tang: tin nháp.
pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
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
