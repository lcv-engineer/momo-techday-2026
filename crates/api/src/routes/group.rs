//! Nhóm và chủ quỹ (quyết định 02/12): chủ quỹ là người tạo nhóm, thêm từng người vào nhóm và là người duy nhất lên
//! kế hoạch / đặt budget. Thành viên nhắn lên kèo thì agent gửi đề xuất riêng cho chủ quỹ (thẻ `kickoff_suggest`).

use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use store::sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ctx::Ctx,
    error::{ApiError, ApiResult},
    state::AppState,
};

/// Chủ quỹ của nhóm trong phiên; `None` khi phiên chưa có nhóm.
pub async fn owner_of(conn: &mut PgConnection, session_id: Uuid) -> ApiResult<Option<Uuid>> {
    let row: Option<(Uuid,)> =
        store::sqlx::query_as("SELECT user_id FROM group_members WHERE session_id = $1 AND role = 'owner'")
            .bind(session_id)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(row.map(|r| r.0))
}

/// Chỉ chủ quỹ lên kế hoạch / đặt budget; thành viên nhận câu chỉ cách gửi đề xuất.
pub async fn require_owner(conn: &mut PgConnection, ctx: &Ctx) -> ApiResult<()> {
    if owner_of(conn, ctx.session.id).await? == Some(ctx.user.0) {
        return Ok(());
    }
    Err(ApiError::Unprocessable(
        "chỉ chủ quỹ lên kế hoạch và đặt budget; bạn nhắn agent để gửi đề xuất cho chủ quỹ".into(),
    ))
}

/// Thành viên nhắn lên kèo / đổi kế hoạch: gửi riêng cho chủ quỹ một thẻ đề xuất kèm nguyên câu; chủ quỹ bấm
/// "Lên kế hoạch" thì câu đó đi qua agent như chủ quỹ tự nhắn. Trả câu trả lời cho người đề xuất.
pub async fn suggest_to_owner(conn: &mut PgConnection, ctx: &Ctx, owner: Uuid, text: &str) -> ApiResult<Value> {
    let names: Vec<(Uuid, String)> = store::sqlx::query_as("SELECT id, display_name FROM users WHERE id = ANY($1)")
        .bind(vec![ctx.user.0, owner])
        .fetch_all(&mut *conn)
        .await?;
    let name = |u: Uuid| names.iter().find(|n| n.0 == u).map(|n| n.1.clone()).unwrap_or_default();
    let (me, owner_name) = (name(ctx.user.0), name(owner));
    let card = json!({ "type": "kickoff_suggest", "from_name": me, "text": text });
    let note = format!("{me} đề xuất: “{text}”");
    // Tin riêng cho chủ quỹ, không thuộc quỹ nào (chưa có kế hoạch): đọc qua `GET /group`.
    store::sqlx::query(
        "INSERT INTO messages (id, session_id, from_user, to_user, channel, text, fund_id, card, status, created_at_sim)
         VALUES ($1,$2,$3,$4,'system',$5,NULL,$6,'sent',$7)",
    )
    .bind(Uuid::new_v4())
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .bind(owner)
    .bind(&note)
    .bind(&card)
    .bind(ctx.session.now())
    .execute(&mut *conn)
    .await?;
    Ok(json!({ "type": "text", "text": format!(
        "Chủ quỹ {owner_name} là người lên kế hoạch và đặt budget cho cả nhóm. Mình đã gửi đề xuất của bạn cho {owner_name}, khi lên kế hoạch cả nhóm sẽ cùng bầu."
    ) }))
}

/// `GET /group`: thành viên nhóm, danh bạ chưa vào nhóm, vai trò của mình; chủ quỹ thấy thêm các đề xuất gửi mình.
pub async fn get(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let people: Vec<(Uuid, String, Option<String>)> = store::sqlx::query_as(
        "SELECT u.id, u.display_name, g.role FROM users u
           LEFT JOIN group_members g ON g.session_id = u.session_id AND g.user_id = u.id
          WHERE u.session_id = $1 AND u.kind = 'personal' ORDER BY u.display_name",
    )
    .bind(ctx.session.id)
    .fetch_all(&mut *conn)
    .await?;
    let my_role = people.iter().find(|p| p.0 == ctx.user.0).and_then(|p| p.2.clone()).unwrap_or_else(|| "none".into());
    let members: Vec<Value> = people
        .iter()
        .filter_map(|(id, name, role)| role.as_ref().map(|r| json!({ "id": id, "name": name, "role": r })))
        .collect();
    let contacts: Vec<Value> =
        people.iter().filter(|p| p.2.is_none()).map(|(id, name, _)| json!({ "id": id, "name": name })).collect();
    let suggestions: Vec<Value> = if my_role == "owner" {
        let rows: Vec<(Uuid, Value)> = store::sqlx::query_as(
            "SELECT id, card FROM messages
              WHERE session_id = $1 AND to_user = $2 AND fund_id IS NULL AND card->>'type' = 'kickoff_suggest'
              ORDER BY created_at_sim DESC LIMIT 10",
        )
        .bind(ctx.session.id)
        .bind(ctx.user.0)
        .fetch_all(&mut *conn)
        .await?;
        rows.into_iter()
            .map(|(id, card)| json!({ "id": id, "from_name": card["from_name"], "text": card["text"] }))
            .collect()
    } else {
        vec![]
    };
    Ok(Json(json!({ "my_role": my_role, "members": members, "contacts": contacts, "suggestions": suggestions })))
}

#[derive(Deserialize)]
pub struct AddReq {
    user_id: Uuid,
}

/// `POST /group/members {user_id}`: chủ quỹ thêm một người trong danh bạ vào nhóm.
pub async fn add(State(state): State<AppState>, ctx: Ctx, Json(req): Json<AddReq>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    if owner_of(&mut conn, ctx.session.id).await? != Some(ctx.user.0) {
        return Err(ApiError::Unprocessable("chỉ chủ quỹ thêm người vào nhóm".into()));
    }
    let row: Option<(String,)> =
        store::sqlx::query_as("SELECT display_name FROM users WHERE id = $1 AND session_id = $2 AND kind = 'personal'")
            .bind(req.user_id)
            .bind(ctx.session.id)
            .fetch_optional(&mut *conn)
            .await?;
    let (name,) = row.ok_or(ApiError::NotFound("không tìm thấy người này trong danh bạ"))?;
    store::sqlx::query(
        "INSERT INTO group_members (session_id, user_id, role, added_at_sim) VALUES ($1,$2,'member',$3)
         ON CONFLICT DO NOTHING",
    )
    .bind(ctx.session.id)
    .bind(req.user_id)
    .bind(ctx.session.now())
    .execute(&mut *conn)
    .await?;
    Ok(Json(json!({ "user_id": req.user_id, "name": name })))
}
