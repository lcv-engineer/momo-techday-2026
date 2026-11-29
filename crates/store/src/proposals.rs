//! Proposal gửi cho chủ quỹ: thẻ cần bấm xác nhận trước khi code thực thi (TS §5).

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{post_message, NewMessage, StoreError};

/// Tạo proposal `intent` cho chủ quỹ và gửi thẻ riêng kèm `text`.
#[allow(clippy::too_many_arguments)]
pub async fn owner_proposal(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    owner: Uuid,
    intent: &str,
    payload: Value,
    text: &str,
    now: DateTime<Utc>,
) -> Result<Uuid, StoreError> {
    let proposal_id = Uuid::new_v4();
    sqlx::query("INSERT INTO proposals (id, session_id, fund_id, user_id, intent, payload) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(proposal_id)
        .bind(session_id)
        .bind(fund_id)
        .bind(owner)
        .bind(intent)
        .bind(&payload)
        .execute(&mut *conn)
        .await?;
    let card = json!({ "type": "proposal", "proposal_id": proposal_id, "intent": intent, "payload": payload });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: Some(owner), text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(proposal_id)
}
