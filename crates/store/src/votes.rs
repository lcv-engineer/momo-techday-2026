//! Biểu quyết (BL §6.5): mở vote, ai được bầu, đếm phiếu và đóng vote.

use chrono::{DateTime, Utc};
use domain::vote;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    apply_rebalance, owner_proposal, pay_expense, post_message, purchase_plan_item, schedule_job, NewMessage,
    StoreError,
};

/// Hạn biểu quyết chi từ quỹ (bill, mua dịch vụ): 1 giờ khi chuyến đi đang đi, còn lại 24 giờ
/// (BL §6.5; quyết định 30/11: tự động theo `trips.phase`, không có nút chọn).
pub async fn spend_vote_hours(conn: &mut PgConnection, fund_id: Uuid) -> Result<i64, StoreError> {
    let (traveling,): (bool,) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM trips WHERE fund_id = $1 AND phase = 'traveling')")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    Ok(if traveling { 1 } else { 24 })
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
    let v = NewVote { session_id, fund_id, subject, subject_id, proposer, question, closes_at_sim, options: None };
    open_vote_with(conn, v, now).await
}

pub struct NewVote<'a> {
    pub session_id: Uuid,
    pub fund_id: Uuid,
    pub subject: &'a str,
    pub subject_id: Option<Uuid>,
    pub proposer: Uuid,
    pub question: &'a str,
    pub closes_at_sim: DateTime<Utc>,
    /// `Some` = vote chọn phương án: `[{key, label, ...}]`, key là `a`, `b` hoặc `c`.
    pub options: Option<Value>,
}

/// Như [`open_vote`], có thể kèm danh sách phương án.
pub async fn open_vote_with(conn: &mut PgConnection, v: NewVote<'_>, now: DateTime<Utc>) -> Result<Uuid, StoreError> {
    let NewVote { session_id, fund_id, subject, subject_id, proposer, question, closes_at_sim, options } = v;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO votes (id, fund_id, subject, subject_id, closes_at_sim, proposer_id, options)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(fund_id)
    .bind(subject)
    .bind(subject_id)
    .bind(closes_at_sim)
    .bind(proposer)
    .bind(&options)
    .execute(&mut *conn)
    .await?;
    schedule_job(conn, session_id, Some(fund_id), "vote_close", closes_at_sim, serde_json::json!({ "vote_id": id }))
        .await?;
    let card = serde_json::json!({ "type": "vote", "vote_id": id, "subject": subject, "closes_at_sim": closes_at_sim,
                                   "options": options });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: question, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(id)
}

/// Người được bầu (BL §6.5, quyết định 29/11 và 02/12): vote kế hoạch / điểm đến thì cả nhóm;
/// vote khác: người đã góp ít nhất một phần (tiền mặt chỉ tính khi đã xác nhận; Ví Trả Sau là `bnpl_sim`, đã tính),
/// hoặc đã xin góp muộn (chia đợt / lùi hạn) trong quỹ này. Người được tặng không bầu.
pub async fn eligible_voters(conn: &mut PgConnection, fund_id: Uuid, subject: &str) -> Result<Vec<Uuid>, StoreError> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT m.user_id FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id
            AND ($2 IN ('plan', 'destination', 'buffer', 'package', 'plan_change', 'bill') OR EXISTS (
                 SELECT 1 FROM payments p JOIN obligations o ON o.id = p.obligation_id
                  WHERE p.fund_id = m.fund_id AND o.user_id = m.user_id
                    AND (p.source <> 'cash' OR p.cash_state = 'confirmed'))
              OR EXISTS (
                 SELECT 1 FROM obligations o JOIN periods pe ON pe.id = o.period_id
                  WHERE pe.fund_id = m.fund_id AND o.user_id = m.user_id AND o.arrangement IS NOT NULL))",
    )
    .bind(fund_id)
    .bind(subject)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Đếm phiếu và đóng vote khi mọi người có quyền bầu đã bầu, hoặc khi hết hạn. Trả trạng thái mới nếu vừa đóng.
/// Gọi từ `POST /votes/:id/ballot` và việc `vote_close`; khóa dòng vote nên hai bên không đóng trùng.
/// Hệ quả của vote (lập quỹ, mua dịch vụ…) do luồng của từng `subject` làm, chưa có ở đây.
pub async fn settle_vote(
    conn: &mut PgConnection,
    vote_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<&'static str>, StoreError> {
    type VoteRow = (Uuid, Uuid, String, Option<Uuid>, DateTime<Utc>, String, Uuid, Option<Value>);
    let row: Option<VoteRow> = sqlx::query_as(
        "SELECT v.fund_id, f.session_id, v.subject, v.subject_id, v.closes_at_sim, v.status, f.owner_id,
                v.options
           FROM votes v JOIN funds f ON f.id = v.fund_id WHERE v.id = $1 FOR UPDATE OF v",
    )
    .bind(vote_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, session_id, subject, subject_id, closes_at, status, owner, options)) = row else {
        return Ok(None);
    };
    if status != "open" {
        return Ok(None);
    }
    let eligible = eligible_voters(conn, fund_id, &subject).await?;
    let ballots: Vec<(Uuid, String)> = sqlx::query_as("SELECT user_id, choice FROM ballots WHERE vote_id = $1")
        .bind(vote_id)
        .fetch_all(&mut *conn)
        .await?;
    if let Some(options) = options {
        let ctx = OptionVote { vote_id, session_id, fund_id, owner, subject: &subject, now };
        return settle_option_vote(conn, &ctx, &options, &eligible, &ballots, now >= closes_at).await;
    }
    let ballots: Vec<(Uuid, vote::Choice)> = ballots
        .into_iter()
        .filter(|(u, _)| eligible.contains(u))
        .map(|(u, c)| (u, if c == "yes" { vote::Choice::Yes } else { vote::Choice::No }))
        .collect();
    let outcome = vote::tally(eligible.len(), &ballots, now >= closes_at);
    let (new_status, text) = match outcome {
        vote::Outcome::Open => return Ok(None),
        vote::Outcome::Passed => ("passed", "Biểu quyết đã thông qua."),
        vote::Outcome::Rejected => ("rejected", "Biểu quyết không được thông qua."),
        vote::Outcome::OwnerDecides => ("owner_decides", "Biểu quyết hòa phiếu, chủ quỹ sẽ quyết định."),
    };
    sqlx::query("UPDATE votes SET status = $2 WHERE id = $1")
        .bind(vote_id)
        .bind(new_status)
        .execute(&mut *conn)
        .await?;
    let decided = Decided { session_id, fund_id, owner, subject_id, now };
    match (subject.as_str(), new_status) {
        // Kế hoạch đã chốt (hoặc hòa, chủ quỹ quyết) → chủ quỹ nhận thẻ "Lập quỹ" để bấm xác nhận.
        // Quỹ lập khi cả phiếu dự phòng cũng xong (quyết định 02/12).
        ("plan", "passed" | "owner_decides") => {
            crate::buffer::propose_trip_fund_if_ready(conn, session_id, fund_id, now).await?;
        }
        ("purchase", "passed") => purchase_after_vote(conn, &decided).await?,
        // Đổi kế hoạch: qua thì áp; hòa thì chủ quỹ quyết (thẻ xác nhận); không qua thì bỏ.
        ("plan_change", "passed") => {
            if let Some(change) = subject_id {
                crate::buffer::apply_plan_change(conn, session_id, fund_id, change, now).await?;
            }
        }
        ("plan_change", "owner_decides") => {
            let payload = serde_json::json!({ "change_id": subject_id });
            let text = "Phiếu đổi kế hoạch hòa. Bạn quyết: bấm xác nhận để đổi.";
            owner_proposal(conn, session_id, fund_id, owner, "plan_change", payload, text, now).await?;
        }
        ("plan_change", "rejected") => {
            if let Some(change) = subject_id {
                crate::buffer::reject_plan_change(conn, change).await?;
            }
        }
        ("purchase", "owner_decides") => {
            let payload = serde_json::json!({ "plan_item_id": subject_id });
            let text = "Biểu quyết mua hòa phiếu. Bạn quyết: bấm xác nhận để mua.";
            owner_proposal(conn, session_id, fund_id, owner, "purchase", payload, text, now).await?;
        }
        ("expense", "passed") => pay_after_vote(conn, &decided).await?,
        ("expense", "owner_decides") => {
            let payload = serde_json::json!({ "expense_id": subject_id });
            let text = "Biểu quyết chi bill hòa phiếu. Bạn quyết: bấm xác nhận để chi từ quỹ.";
            owner_proposal(conn, session_id, fund_id, owner, "pay_expense", payload, text, now).await?;
        }
        ("expense", "rejected") => {
            sqlx::query("UPDATE expenses SET status = 'rejected' WHERE id = $1 AND status = 'voting'")
                .bind(subject_id)
                .execute(&mut *conn)
                .await?;
        }
        _ => {}
    }
    let card =
        serde_json::json!({ "type": "vote_result", "vote_id": vote_id, "subject": subject, "status": new_status });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(Some(new_status))
}

struct OptionVote<'a> {
    vote_id: Uuid,
    session_id: Uuid,
    fund_id: Uuid,
    owner: Uuid,
    subject: &'a str,
    now: DateTime<Utc>,
}

/// Phương án `key` trong danh sách phương án của vote.
pub fn vote_option<'a>(options: &'a Value, key: &str) -> Option<&'a Value> {
    options.as_array()?.iter().find(|o| o.get("key").and_then(Value::as_str) == Some(key))
}

/// Áp phương án thắng của vote chọn phương án, theo loại vote: dự phòng (`buffer`) hoặc cách bù tiền (`rebalance`).
pub async fn apply_option(
    conn: &mut PgConnection,
    subject: &str,
    session_id: Uuid,
    fund_id: Uuid,
    option: &Value,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    match subject {
        "buffer" => crate::buffer::apply_buffer(conn, session_id, fund_id, option, now).await,
        "package" => crate::buffer::apply_package(conn, session_id, fund_id, option, now).await,
        // Phiếu "bill sai" (03/12): giữ bill / bỏ phần người báo sai / người gửi tự chịu.
        "bill" => crate::bill_confirm::apply_bill_option(conn, option, now).await,
        _ => apply_rebalance(conn, session_id, fund_id, option, now).await,
    }
}

/// Đếm phiếu vote chọn phương án (`domain::vote::tally_options`). Thắng → áp phương án;
/// hòa → mỗi phương án một thẻ cho chủ quỹ, chủ quỹ xác nhận một thẻ thì các thẻ kia tự hủy.
async fn settle_option_vote(
    conn: &mut PgConnection,
    v: &OptionVote<'_>,
    options: &Value,
    eligible: &[Uuid],
    ballots: &[(Uuid, String)],
    expired: bool,
) -> Result<Option<&'static str>, StoreError> {
    let list = options.as_array().cloned().unwrap_or_default();
    let keys: Vec<&str> = list.iter().filter_map(|o| o.get("key").and_then(Value::as_str)).collect();
    let counts: Vec<usize> =
        keys.iter().map(|k| ballots.iter().filter(|(u, c)| eligible.contains(u) && c.as_str() == *k).count()).collect();
    let (new_status, result, text) = match vote::tally_options(eligible.len(), &counts, expired) {
        vote::OptionOutcome::Open => return Ok(None),
        vote::OptionOutcome::Won(i) => {
            let label = list[i].get("label").and_then(Value::as_str).unwrap_or_default();
            ("passed", Some(keys[i]), format!("Nhóm đã chọn: {label}"))
        }
        vote::OptionOutcome::OwnerDecides => {
            ("owner_decides", None, "Biểu quyết hòa phiếu, chủ quỹ sẽ quyết định.".into())
        }
    };
    sqlx::query("UPDATE votes SET status = $2, result = $3 WHERE id = $1")
        .bind(v.vote_id)
        .bind(new_status)
        .bind(result)
        .execute(&mut *conn)
        .await?;
    match result {
        Some(key) => {
            let option = list.iter().find(|o| o.get("key").and_then(Value::as_str) == Some(key)).cloned();
            if let Some(option) = option {
                apply_option(conn, v.subject, v.session_id, v.fund_id, &option, v.now).await?;
            }
        }
        None => {
            for o in &list {
                let label = o.get("label").and_then(Value::as_str).unwrap_or_default();
                let payload = serde_json::json!({ "vote_id": v.vote_id, "option": o.get("key") });
                let text = format!("Biểu quyết hòa phiếu. Bạn quyết: bấm xác nhận nếu chọn \u{201c}{label}\u{201d}.");
                owner_proposal(conn, v.session_id, v.fund_id, v.owner, "rebalance", payload, &text, v.now).await?;
            }
        }
    }
    let card = serde_json::json!({ "type": "vote_result", "vote_id": v.vote_id, "subject": v.subject,
                                   "status": new_status, "result": result });
    post_message(
        conn,
        NewMessage {
            session_id: v.session_id,
            fund_id: v.fund_id,
            to_user: None,
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: v.now,
        },
    )
    .await?;
    Ok(Some(new_status))
}

struct Decided {
    session_id: Uuid,
    fund_id: Uuid,
    owner: Uuid,
    subject_id: Option<Uuid>,
    now: DateTime<Utc>,
}

/// Vote chi bill thông qua → chi ngay. Quỹ không còn đủ tiền thì báo chủ quỹ, không làm hỏng việc đóng vote.
async fn pay_after_vote(conn: &mut PgConnection, d: &Decided) -> Result<(), StoreError> {
    let Some(expense_id) = d.subject_id else { return Ok(()) };
    match pay_expense(conn, expense_id, d.now).await {
        Ok(_) => Ok(()),
        Err(StoreError::Ledger(_) | StoreError::State(_)) => {
            let text = "Biểu quyết chi bill đã thông qua nhưng quỹ chưa đủ tiền hoặc bill đã hủy.";
            let m = NewMessage {
                session_id: d.session_id,
                fund_id: d.fund_id,
                to_user: Some(d.owner),
                text,
                card: None,
                draft: false,
                at_sim: d.now,
            };
            post_message(conn, m).await?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// Vote mua thông qua → mua ngay. Quỹ không còn đủ tiền thì báo chủ quỹ, không làm hỏng việc đóng vote.
async fn purchase_after_vote(conn: &mut PgConnection, d: &Decided) -> Result<(), StoreError> {
    let Some(item_id) = d.subject_id else { return Ok(()) };
    match purchase_plan_item(conn, item_id, d.owner, d.now).await {
        Ok(_) => Ok(()),
        Err(err @ (StoreError::Ledger(_) | StoreError::State(_))) => {
            let why = match &err {
                StoreError::State(w) => (*w).to_string(),
                _ => "quỹ chưa đủ tiền".to_string(),
            };
            let text = format!("Biểu quyết mua đã thông qua nhưng mình chưa mua được: {why}.");
            let text = text.as_str();
            post_message(
                conn,
                NewMessage {
                    session_id: d.session_id,
                    fund_id: d.fund_id,
                    to_user: Some(d.owner),
                    text,
                    card: None,
                    draft: false,
                    at_sim: d.now,
                },
            )
            .await?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}
