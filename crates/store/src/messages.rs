//! Tin từ agent vào nhóm hoặc riêng cho một người (bảng `messages`).

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::StoreError;

pub struct NewMessage<'a> {
    pub session_id: Uuid,
    pub fund_id: Uuid,
    /// `None` = tin vào nhóm.
    pub to_user: Option<Uuid>,
    pub text: &'a str,
    pub card: Option<serde_json::Value>,
    /// Dịp tang: `true` = tin nháp, chỉ gửi khi chủ quỹ duyệt (BL §6.4).
    pub draft: bool,
    pub at_sim: DateTime<Utc>,
}

/// Tin từ hệ thống (agent) vào nhóm hoặc riêng cho một người.
pub async fn post_message(conn: &mut PgConnection, m: NewMessage<'_>) -> Result<Uuid, StoreError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, fund_id, card, status, created_at_sim)
         VALUES ($1,$2,NULL,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(id)
    .bind(m.session_id)
    .bind(m.to_user)
    .bind(if m.to_user.is_some() { "system" } else { "group" })
    .bind(m.text)
    .bind(m.fund_id)
    .bind(m.card)
    .bind(if m.draft { "draft" } else { "sent" })
    .bind(m.at_sim)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}
