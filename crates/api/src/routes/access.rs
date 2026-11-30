//! Quyền và tạo quỹ dùng chung cho các route.

use store::sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
};

/// Vai của người gọi trong quỹ (`owner` | `co` | `member`). Không phải thành viên còn trong quỹ, hoặc quỹ ở sandbox
/// khác, đều trả 404 để không lộ quỹ có tồn tại hay không.
pub async fn member_role(conn: &mut PgConnection, ctx: &Ctx, fund_id: Uuid) -> ApiResult<String> {
    let row: Option<(String,)> = store::sqlx::query_as(
        "SELECT m.role FROM fund_members m JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.user_id = $2 AND f.session_id = $3 AND m.left_at IS NULL",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    row.map(|r| r.0).ok_or(ApiError::NotFound("không tìm thấy quỹ"))
}

pub struct NewFund<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub occasion: &'a str,
    pub split_mode: &'a str,
    /// Quỹ minh bạch (BL D2): khoản chi vượt ngưỡng phải biểu quyết.
    pub transparent: bool,
    pub status: &'a str,
    pub deadline_sim: chrono::DateTime<chrono::Utc>,
    pub honoree_id: Option<Uuid>,
    /// Thành viên; người gọi là chủ quỹ và luôn được thêm.
    pub members: &'a [Uuid],
}

/// Tạo tài khoản quỹ, dòng `funds` và `fund_members`. Gọi bên trong một DB transaction.
pub async fn insert_fund(conn: &mut PgConnection, ctx: &Ctx, f: NewFund<'_>) -> ApiResult<Uuid> {
    let fund_id = Uuid::new_v4();
    let account_id = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO accounts (id, user_id, session_id, type, number, holder_name) VALUES ($1,$2,$3,'fund',$4,$5)",
    )
    .bind(account_id)
    .bind(ctx.user.0)
    .bind(ctx.session.id)
    .bind(format!("QUY-{}", fund_id.simple().to_string()[..8].to_uppercase()))
    .bind(f.title)
    .execute(&mut *conn)
    .await?;
    store::sqlx::query(
        "INSERT INTO funds (id, session_id, owner_id, account_id, kind, title, occasion, split_mode, deadline_sim,
                            honoree_id, status, created_at_sim, transparent)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(account_id)
    .bind(f.kind)
    .bind(f.title)
    .bind(f.occasion)
    .bind(f.split_mode)
    .bind(f.deadline_sim)
    .bind(f.honoree_id)
    .bind(f.status)
    .bind(ctx.session.now())
    .bind(f.transparent)
    .execute(&mut *conn)
    .await?;
    let others = f.members.iter().filter(|m| **m != ctx.user.0);
    for (user, role) in std::iter::once((&ctx.user.0, "owner")).chain(others.map(|m| (m, "member"))) {
        store::sqlx::query("INSERT INTO fund_members (fund_id, user_id, role) VALUES ($1,$2,$3)")
            .bind(fund_id)
            .bind(user)
            .bind(role)
            .execute(&mut *conn)
            .await?;
    }
    Ok(fund_id)
}
