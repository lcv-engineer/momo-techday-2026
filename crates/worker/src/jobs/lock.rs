//! `lock_check` (BL §7.5): tới hạn chốt tiền, báo nhóm còn thiếu bao nhiêu và các phương án; nhắc riêng người còn nợ.
//!
//! shortcut: chỉ báo phương án bằng tin nhắn, chưa mở biểu quyết chọn phương án (vote hiện chỉ có Đồng ý / Không).

use domain::{plan, AccountId};
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use super::{uuid_field, Job, Next};

pub(super) async fn run(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let fund_id = uuid_field(&job.payload, "fund_id")?;
    let fund: Option<(String, Uuid, String)> =
        store::sqlx::query_as("SELECT status, account_id, title FROM funds WHERE id = $1 AND kind = 'trip'")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((status, account, title)) = fund else { return Ok(Next::Done) };
    if status != "collecting" {
        return Ok(Next::Done);
    }
    store::sqlx::query("UPDATE trips SET phase = 'pre_trip' WHERE fund_id = $1")
        .bind(fund_id)
        .execute(&mut *conn)
        .await?;

    // Tự mua vé đúng hạn chốt (quyết định 03/12): kế hoạch đã được nhóm thông qua = đồng ý mua. Mua các món đặt được
    // còn lại theo thứ tự vé đi lại → chỗ ở → vé tham quan, món nào quỹ còn đủ tiền thì mua; món không đủ để lại và
    // báo trong tin chốt tiền bên dưới.
    let (owner,): (Uuid,) =
        store::sqlx::query_as("SELECT owner_id FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
    let todo: Vec<(Uuid, String, i64)> = store::sqlx::query_as(
        "SELECT id, name, est_amount FROM plan_items
          WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NOT NULL
          ORDER BY CASE category WHEN 'transport' THEN 1 WHEN 'stay' THEN 2 WHEN 'activity' THEN 3 ELSE 4 END,
                   est_amount DESC",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let (mut bought, mut left) = (vec![], vec![]);
    for (item, name, amount) in todo {
        if store::purchase_blocker(conn, item, job.now).await?.is_some() {
            continue;
        }
        if store::balance(conn, AccountId(account)).await? >= amount {
            store::purchase_plan_item(conn, item, owner, job.now).await?;
            bought.push(name);
        } else {
            left.push(name);
        }
    }
    if !bought.is_empty() || !left.is_empty() {
        let text = if left.is_empty() {
            format!(
                "Tới hạn chốt, kế hoạch đã được nhóm thông qua nên mình đã tự mua {} món: {}. Vé của từng người ở mục Vé của tôi.",
                bought.len(),
                bought.join(", ")
            )
        } else {
            format!(
                "Tới hạn chốt, mình đã tự mua {} món quỹ đủ tiền{}. Chưa đủ tiền mua: {}.",
                bought.len(),
                if bought.is_empty() { String::new() } else { format!(" ({})", bought.join(", ")) },
                left.join(", ")
            )
        };
        let m = NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: None,
            text: &text,
            card: None,
            draft: false,
            at_sim: job.now,
        };
        store::post_message(conn, m).await?;
    }

    let (total, purchased): (i64, i64) = store::sqlx::query_as(
        "SELECT COALESCE(SUM(est_amount) FILTER (WHERE status <> 'cancelled'), 0)::BIGINT,
                COALESCE(SUM(est_amount) FILTER (WHERE status = 'purchased'), 0)::BIGINT
           FROM plan_items WHERE fund_id = $1",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let in_fund = store::balance(conn, AccountId(account)).await?;
    let missing = plan::shortfall(total, in_fund, purchased);

    let text = if missing == 0 {
        format!("Tới hạn chốt tiền quỹ \u{201c}{title}\u{201d}: quỹ đã đủ tiền theo dự toán.")
    } else {
        let (people,): (i64,) =
            store::sqlx::query_as("SELECT COUNT(*) FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
                .bind(fund_id)
                .fetch_one(&mut *conn)
                .await?;
        let each = (missing + people.max(1) - 1) / people.max(1);
        let cuttable: Vec<(String,)> = store::sqlx::query_as(
            "SELECT name FROM plan_items WHERE fund_id = $1 AND status = 'planned' AND category <> 'buffer' ORDER BY est_amount",
        )
        .bind(fund_id)
        .fetch_all(&mut *conn)
        .await?;
        let cuttable: Vec<String> = cuttable.into_iter().map(|c| c.0).collect();
        format!(
            "Tới hạn chốt tiền quỹ \u{201c}{title}\u{201d}: còn thiếu {} so với dự toán. Phương án: (1) mỗi người bù {} một lần; \
             (2) cắt bớt hạng mục chưa mua: {}.",
            fmt_vnd(missing),
            fmt_vnd(each),
            if cuttable.is_empty() { "không còn".into() } else { cuttable.join(", ") }
        )
    };
    store::post_message(
        conn,
        NewMessage {
            session_id: job.session_id,
            fund_id,
            to_user: None,
            text: &text,
            card: None,
            draft: false,
            at_sim: job.now,
        },
    )
    .await?;

    // Nhắc riêng từng người còn nợ phần góp (không nêu tên ai trong nhóm).
    let owing: Vec<(Uuid, i64)> = store::sqlx::query_as(&format!(
        "SELECT o.user_id, SUM(o.amount_due - {})::BIGINT FROM obligations o JOIN periods pe ON pe.id = o.period_id
          WHERE pe.fund_id = $1 AND o.parent_id IS NULL
            AND NOT EXISTS (SELECT 1 FROM fund_members m
                             WHERE m.fund_id = pe.fund_id AND m.user_id = o.user_id AND m.left_at IS NOT NULL)
          GROUP BY o.user_id",
        store::PAID_SQL
    ))
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    for (user, owed) in owing.into_iter().filter(|o| o.1 > 0) {
        let text = format!("Tới hạn chốt tiền: bạn còn {} chưa góp cho quỹ \u{201c}{title}\u{201d}.", fmt_vnd(owed));
        store::post_message(
            conn,
            NewMessage {
                session_id: job.session_id,
                fund_id,
                to_user: Some(user),
                text: &text,
                card: None,
                draft: false,
                at_sim: job.now,
            },
        )
        .await?;
    }
    Ok(Next::Done)
}
