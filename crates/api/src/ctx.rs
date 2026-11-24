//! Ngữ cảnh mỗi request: sandbox nào, đang đóng vai người dùng nào.
//!
//! - `Authorization: Bearer <token sandbox>`
//! - `X-Acting-User: <user id>`: giao diện demo có hai điện thoại (người chuyển / người nhận)
//!   nên mỗi request nói rõ đang thao tác bằng vai nào. Server kiểm tra user thuộc sandbox.

use axum::{extract::FromRequestParts, http::request::Parts};
use chrono::{DateTime, Utc};
use domain::{AccountId, UserId};
use uuid::Uuid;

use crate::{error::ApiError, state::AppState};

pub struct Session {
    pub id: Uuid,
    pub clock_offset_s: i64,
}

impl Session {
    pub fn now(&self) -> DateTime<Utc> {
        store::sim_now(self.clock_offset_s)
    }
}

pub struct Ctx {
    pub session: Session,
    pub user: UserId,
    pub account: AccountId,
}

fn bearer(parts: &Parts) -> Option<&str> {
    parts.headers.get("authorization")?.to_str().ok()?.strip_prefix("Bearer ")
}

impl FromRequestParts<AppState> for Session {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = bearer(parts).ok_or(ApiError::Unauthorized)?;
        let row: Option<(Uuid, i64)> = store::sqlx::query_as(
            "SELECT id, clock_offset_s FROM sandbox_sessions WHERE token = $1 AND expires_at > now()",
        )
        .bind(token)
        .fetch_optional(&state.pool)
        .await?;
        let (id, clock_offset_s) = row.ok_or(ApiError::Unauthorized)?;
        Ok(Session { id, clock_offset_s })
    }
}

impl FromRequestParts<AppState> for Ctx {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state).await?;
        let user_id: Uuid = parts
            .headers
            .get("x-acting-user")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok())
            .ok_or(ApiError::BadRequest("thiếu header X-Acting-User".into()))?;
        let row: Option<(Uuid,)> = store::sqlx::query_as(
            "SELECT a.id FROM users u JOIN accounts a ON a.user_id = u.id
              WHERE u.id = $1 AND u.session_id = $2 AND a.type = 'wallet'",
        )
        .bind(user_id)
        .bind(session.id)
        .fetch_optional(&state.pool)
        .await?;
        let (account,) = row.ok_or(ApiError::Unauthorized)?;
        Ok(Ctx { session, user: UserId(user_id), account: AccountId(account) })
    }
}
