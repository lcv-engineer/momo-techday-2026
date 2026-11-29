//! Biểu quyết (BL §6.5): mở vote, ai được bầu, đếm phiếu và đóng vote.

use chrono::{DateTime, Utc};
use domain::vote;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{post_message, schedule_job, NewMessage, StoreError};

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
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO votes (id, fund_id, subject, subject_id, closes_at_sim, proposer_id) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(fund_id)
    .bind(subject)
    .bind(subject_id)
    .bind(closes_at_sim)
    .bind(proposer)
    .execute(&mut *conn)
    .await?;
    schedule_job(conn, session_id, Some(fund_id), "vote_close", closes_at_sim, serde_json::json!({ "vote_id": id }))
        .await?;
    let card = serde_json::json!({ "type": "vote", "vote_id": id, "subject": subject, "closes_at_sim": closes_at_sim });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: question, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(id)
}

/// Người được bầu (BL §6.5, quyết định 29/11): vote kế hoạch / điểm đến thì cả nhóm;
/// vote khác chỉ người đã góp ít nhất một phần (tiền mặt chỉ tính khi đã xác nhận). Người được tặng không bầu.
pub async fn eligible_voters(conn: &mut PgConnection, fund_id: Uuid, subject: &str) -> Result<Vec<Uuid>, StoreError> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT m.user_id FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id
            AND ($2 IN ('plan', 'destination') OR EXISTS (
                 SELECT 1 FROM payments p JOIN obligations o ON o.id = p.obligation_id
                  WHERE p.fund_id = m.fund_id AND o.user_id = m.user_id
                    AND (p.source <> 'cash' OR p.cash_state = 'confirmed')))",
    )
    .bind(fund_id)
    .bind(subject)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Đếm phiếu và đóng vote nếu đã có kết quả (sớm, hoặc khi hết hạn). Trả trạng thái mới nếu vừa đóng.
/// Gọi từ `POST /votes/:id/ballot` và việc `vote_close`; khóa dòng vote nên hai bên không đóng trùng.
/// Hệ quả của vote (lập quỹ, mua dịch vụ…) do luồng của từng `subject` làm, chưa có ở đây.
pub async fn settle_vote(
    conn: &mut PgConnection,
    vote_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<&'static str>, StoreError> {
    type VoteRow = (Uuid, Uuid, String, DateTime<Utc>, String, Option<Uuid>);
    let row: Option<VoteRow> = sqlx::query_as(
        "SELECT v.fund_id, f.session_id, v.subject, v.closes_at_sim, v.status, v.proposer_id
           FROM votes v JOIN funds f ON f.id = v.fund_id WHERE v.id = $1 FOR UPDATE OF v",
    )
    .bind(vote_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, session_id, subject, closes_at, status, proposer)) = row else { return Ok(None) };
    if status != "open" {
        return Ok(None);
    }
    let eligible = eligible_voters(conn, fund_id, &subject).await?;
    let ballots: Vec<(Uuid, String)> = sqlx::query_as("SELECT user_id, choice FROM ballots WHERE vote_id = $1")
        .bind(vote_id)
        .fetch_all(&mut *conn)
        .await?;
    let ballots: Vec<(Uuid, vote::Choice)> = ballots
        .into_iter()
        .filter(|(u, _)| eligible.contains(u))
        .map(|(u, c)| (u, if c == "yes" { vote::Choice::Yes } else { vote::Choice::No }))
        .collect();
    let outcome = vote::tally(eligible.len(), &ballots, proposer.unwrap_or_default(), now >= closes_at);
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
    // Kế hoạch chuyến đi đã chốt (hoặc hòa, chủ quỹ quyết) → chủ quỹ nhận thẻ "Lập quỹ" để bấm xác nhận.
    if subject == "plan" && new_status != "rejected" {
        let (owner,): (Uuid,) =
            sqlx::query_as("SELECT owner_id FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
        let proposal_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO proposals (id, session_id, fund_id, user_id, intent, payload)
             VALUES ($1,$2,$3,$4,'create_trip_fund',$5)",
        )
        .bind(proposal_id)
        .bind(session_id)
        .bind(fund_id)
        .bind(owner)
        .bind(serde_json::json!({ "fund_id": fund_id }))
        .execute(&mut *conn)
        .await?;
        let card = serde_json::json!({ "type": "proposal", "proposal_id": proposal_id, "intent": "create_trip_fund" });
        post_message(
            conn,
            NewMessage {
                session_id,
                fund_id,
                to_user: Some(owner),
                text: "Kế hoạch đã chốt. Bấm xác nhận để lập quỹ và mở kỳ góp đầu tiên.",
                card: Some(card),
                draft: false,
                at_sim: now,
            },
        )
        .await?;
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
