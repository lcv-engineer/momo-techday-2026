//! `remind`: nhắc riêng người chưa góp đủ (BL §6.4, §7.2).

use chrono::{DateTime, Utc};
use serde_json::json;
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use super::{quiet_until, superseded, uuid_field, Job, Next};

type RemindRow = (Uuid, i64, DateTime<Utc>, Option<Uuid>, Option<String>, Uuid, String, String, String);

/// Phần góp cần nhắc: dòng gốc nhận tiền; khi chia đợt, mỗi đợt là một dòng con chỉ để lên lịch.
struct Target {
    /// Dòng gốc: nút "Góp" trả vào đây.
    obligation_id: Uuid,
    user_id: Uuid,
    /// Còn phải góp tính tới hạn của lần nhắc này.
    remaining: i64,
    due_at: DateTime<Utc>,
    installment: bool,
    fund_id: Uuid,
    title: String,
    occasion: String,
    fund_status: String,
}

async fn paid(conn: &mut PgConnection, obligation_id: Uuid) -> anyhow::Result<i64> {
    let (paid,): (i64,) =
        store::sqlx::query_as(&format!("SELECT {} FROM obligations o WHERE o.id = $1", store::PAID_SQL))
            .bind(obligation_id)
            .fetch_one(&mut *conn)
            .await?;
    Ok(paid)
}

async fn load(conn: &mut PgConnection, ob_id: Uuid) -> anyhow::Result<Option<Target>> {
    let row: Option<RemindRow> = store::sqlx::query_as(
        "SELECT o.user_id, o.amount_due, o.due_at_sim, o.parent_id, o.arrangement, f.id, f.title, f.occasion, f.status
           FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN funds f ON f.id = pe.fund_id
          WHERE o.id = $1 AND NOT EXISTS (SELECT 1 FROM fund_members m
                                           WHERE m.fund_id = f.id AND m.user_id = o.user_id AND m.left_at IS NOT NULL)",
    )
    .bind(ob_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((user_id, due, due_at, parent, arrangement, fund_id, title, occasion, fund_status)) = row else {
        return Ok(None);
    };
    let (obligation_id, owed) = match parent {
        // Một đợt: phải góp đủ tổng các đợt có hạn tới hạn này.
        Some(parent) => {
            let (owed,): (i64,) = store::sqlx::query_as(
                "SELECT COALESCE(SUM(amount_due), 0)::BIGINT FROM obligations WHERE parent_id = $1 AND due_at_sim <= $2",
            )
            .bind(parent)
            .bind(due_at)
            .fetch_one(&mut *conn)
            .await?;
            (parent, owed)
        }
        // Dòng gốc đã chia đợt: các đợt tự nhắc.
        None if arrangement.as_deref() == Some("installment") => return Ok(None),
        None => (ob_id, due),
    };
    let remaining = owed - paid(conn, obligation_id).await?;
    Ok(Some(Target {
        obligation_id,
        user_id,
        remaining,
        due_at,
        installment: parent.is_some(),
        fund_id,
        title,
        occasion,
        fund_status,
    }))
}

/// `remind`: nhắc riêng người chưa góp đủ (BL §6.4). Người đã đủ không bao giờ bị nhắc. Dịp tang: tin nháp.
pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let ob_id = uuid_field(&job.payload, "obligation_id")?;
    if superseded(conn, job, "obligation_id", ob_id).await? {
        return Ok(Next::Done);
    }
    let Some(t) = load(conn, ob_id).await? else { return Ok(Next::Done) };
    if (t.fund_status != "collecting" && t.fund_status != "spending") || t.remaining <= 0 {
        return Ok(Next::Done);
    }
    if let Some(at) = quiet_until(job.now) {
        return Ok(Next::Later(at));
    }
    let stage = match job.run_at.cmp(&t.due_at) {
        std::cmp::Ordering::Less => Stage::Before,
        std::cmp::Ordering::Equal => Stage::OnDay,
        std::cmp::Ordering::Greater => Stage::After,
    };
    let deadline = store::vn_time(t.due_at).format("%d/%m").to_string();
    let text = remind_text(&t.occasion, stage, &t.title, &fmt_vnd(t.remaining), &deadline);
    // Đã chia đợt thì không mời "cần thêm thời gian" lần nữa.
    let actions = if t.installment { json!(["pay"]) } else { json!(["pay", "need_time"]) };
    let card = json!({ "type": "remind", "obligation_id": t.obligation_id, "remaining": t.remaining,
                       "due_at_sim": t.due_at, "installment": t.installment, "actions": actions });
    store::post_message(
        conn,
        NewMessage {
            session_id: job.session_id,
            fund_id: t.fund_id,
            to_user: Some(t.user_id),
            text: &text,
            card: Some(card),
            draft: t.occasion == "sensitive",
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
