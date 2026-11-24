//! Tạo sandbox cho từng giám khảo, seed dữ liệu demo, tua đồng hồ.

use axum::{extract::State, Json};
use chrono::{DateTime, Duration, Utc};
use domain::{AccountId, Amount, UserId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use store::{sqlx::PgConnection, NewTransfer};
use uuid::Uuid;

use crate::{
    ctx::{Ctx, Session},
    error::{ApiError, ApiResult},
    state::AppState,
};

const SESSION_TTL_HOURS: i64 = 48;

#[derive(Serialize)]
pub struct SeededUser {
    id: Uuid,
    name: String,
    role: &'static str,
    account_number: String,
}

#[derive(Serialize)]
pub struct CreatedSandbox {
    token: String,
    session_id: Uuid,
    users: Vec<SeededUser>,
}

struct Seed<'a> {
    name: &'a str,
    kind: &'a str,
    role: &'static str,
    is_bot: bool,
    number: &'a str,
    account_type: &'a str,
}

async fn create_user(
    conn: &mut PgConnection,
    session_id: Uuid,
    now: DateTime<Utc>,
    s: &Seed<'_>,
) -> Result<(UserId, AccountId), ApiError> {
    let user = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO users (id, session_id, display_name, kind, role, is_bot, created_at_sim)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(user)
    .bind(session_id)
    .bind(s.name)
    .bind(s.kind)
    .bind(s.role)
    .bind(s.is_bot)
    .bind(now - Duration::days(365))
    .execute(&mut *conn)
    .await?;
    let account = Uuid::new_v4();
    store::sqlx::query(
        "INSERT INTO accounts (id, user_id, session_id, type, number, holder_name) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(account)
    .bind(user)
    .bind(session_id)
    .bind(s.account_type)
    .bind(s.number)
    .bind(s.name)
    .execute(&mut *conn)
    .await?;
    Ok((UserId(user), AccountId(account)))
}

async fn add_contact(conn: &mut PgConnection, owner: UserId, account: AccountId, alias: &str) -> ApiResult<()> {
    store::sqlx::query("INSERT INTO contacts (owner_user_id, account_id, alias) VALUES ($1,$2,$3)")
        .bind(owner.0)
        .bind(account.0)
        .bind(alias)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn seed_transfer(
    conn: &mut PgConnection,
    session_id: Uuid,
    from: AccountId,
    to: AccountId,
    vnd: i64,
    memo: &str,
    kind: &str,
    at: DateTime<Utc>,
) -> ApiResult<()> {
    let key = format!("seed:{}", Uuid::new_v4());
    store::execute_transfer(
        conn,
        NewTransfer {
            session_id,
            from,
            to,
            amount: Amount::new(vnd)?,
            memo,
            kind,
            refund_of: None,
            idempotency_key: &key,
            precheck_id: None,
            at_sim: at,
            skip_funds_check: kind == "topup",
        },
    )
    .await?;
    Ok(())
}

/// `POST /sandbox`: mỗi giám khảo bấm một nút là có bộ dữ liệu riêng, không cần đăng ký.
pub async fn create(State(state): State<AppState>) -> ApiResult<Json<CreatedSandbox>> {
    let session_id = Uuid::new_v4();
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let now = Utc::now();
    let mut tx = state.pool.begin().await?;

    store::sqlx::query("INSERT INTO sandbox_sessions (id, token, expires_at) VALUES ($1,$2,$3)")
        .bind(session_id)
        .bind(&token)
        .bind(now + Duration::hours(SESSION_TTL_HOURS))
        .execute(&mut *tx)
        .await?;

    let seeds = [
        Seed { name: "Quỹ hệ thống", kind: "system", role: "system", is_bot: true, number: "SYS-0000", account_type: "system" },
        Seed { name: "Bạn", kind: "personal", role: "sender", is_bot: false, number: "0901000001", account_type: "wallet" },
        Seed { name: "Trần Thị Bình", kind: "personal", role: "receiver", is_bot: false, number: "0933333333", account_type: "wallet" },
        Seed { name: "Nguyễn Thị Mai", kind: "personal", role: "contact", is_bot: true, number: "0912345678", account_type: "wallet" },
        Seed { name: "Nguyễn Văn An", kind: "personal", role: "contact", is_bot: true, number: "0987654321", account_type: "wallet" },
        Seed { name: "Nguyễn Văn Anh", kind: "personal", role: "lookalike", is_bot: true, number: "0987654312", account_type: "wallet" },
        Seed { name: "Cửa hàng Trái Cây Xanh", kind: "merchant", role: "merchant", is_bot: true, number: "0966666666", account_type: "wallet" },
        Seed { name: "Lê Văn Lạ", kind: "personal", role: "stranger_bot", is_bot: true, number: "0977777777", account_type: "wallet" },
    ];
    let mut ids = Vec::with_capacity(seeds.len());
    for s in &seeds {
        ids.push(create_user(&mut tx, session_id, now, s).await?);
    }
    let [(_, sys), (me_u, me), (_, binh), (_, mai), (_, an), _, (_, shop), (_, stranger)] = ids[..] else {
        unreachable!("seed list has 8 entries")
    };

    add_contact(&mut tx, me_u, mai, "Mẹ").await?;
    add_contact(&mut tx, me_u, an, "Nguyễn Văn An").await?;
    add_contact(&mut tx, me_u, shop, "Trái Cây Xanh").await?;

    let start = now - Duration::days(200);
    seed_transfer(&mut tx, session_id, sys, me, 80_000_000, "Nạp tiền", "topup", start).await?;
    seed_transfer(&mut tx, session_id, sys, binh, 5_000_000, "Nạp tiền", "topup", start).await?;
    seed_transfer(&mut tx, session_id, sys, stranger, 10_000_000, "Nạp tiền", "topup", start).await?;
    for i in 1..=6 {
        seed_transfer(&mut tx, session_id, me, mai, 2_000_000, "Gửi mẹ tiền chợ", "transfer", now - Duration::days(30 * i)).await?;
    }
    for i in 1..=4 {
        seed_transfer(&mut tx, session_id, me, an, 500_000, "Trả tiền ăn", "transfer", now - Duration::days(20 * i + 3)).await?;
    }
    for i in 1..=3 {
        seed_transfer(&mut tx, session_id, me, shop, 150_000, "Mua trái cây", "transfer", now - Duration::days(10 * i + 1)).await?;
    }

    tx.commit().await?;

    let users = seeds
        .iter()
        .zip(ids.iter())
        .filter(|(s, _)| matches!(s.role, "sender" | "receiver"))
        .map(|(s, (u, _))| SeededUser { id: u.0, name: s.name.to_string(), role: s.role, account_number: s.number.to_string() })
        .collect();
    Ok(Json(CreatedSandbox { token, session_id, users }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockReq {
    hours: i64,
}

/// `POST /sandbox/clock`: tua đồng hồ sandbox để thấy luồng nhắc T+24h, T+72h, T+7 ngày.
pub async fn advance_clock(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<ClockReq>,
) -> ApiResult<Json<Value>> {
    if !(1..=24 * 14).contains(&req.hours) {
        return Err(ApiError::BadRequest("hours phải trong khoảng 1..336".into()));
    }
    let (offset,): (i64,) = store::sqlx::query_as(
        "UPDATE sandbox_sessions SET clock_offset_s = clock_offset_s + $2 WHERE id = $1 RETURNING clock_offset_s",
    )
    .bind(session.id)
    .bind(req.hours * 3600)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(json!({ "now_sim": store::sim_now(offset), "clock_offset_s": offset })))
}

type TxRow = (Uuid, String, String, i64, String, String, DateTime<Utc>, bool);
type InboxRow = (Uuid, Option<String>, String, String, Option<Uuid>, DateTime<Utc>);

/// `GET /me`: số dư, danh bạ, giao dịch gần đây, hộp thư, theo vai đang đóng.
pub async fn me(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let balance = store::balance(&mut conn, ctx.account).await?;

    let (name, number): (String, String) = store::sqlx::query_as(
        "SELECT u.display_name, a.number FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.id = $1",
    )
    .bind(ctx.account.0)
    .fetch_one(&mut *conn)
    .await?;

    let contacts: Vec<(String, String)> = store::sqlx::query_as(
        "SELECT c.alias, a.number FROM contacts c JOIN accounts a ON a.id = c.account_id
          WHERE c.owner_user_id = $1 ORDER BY c.alias",
    )
    .bind(ctx.user.0)
    .fetch_all(&mut *conn)
    .await?;

    let txs: Vec<TxRow> = store::sqlx::query_as(
        "SELECT t.id, fa.holder_name, ta.holder_name, t.amount, t.memo, t.kind, t.created_at_sim,
                t.from_account = $1 AS outgoing
           FROM transactions t
           JOIN accounts fa ON fa.id = t.from_account
           JOIN accounts ta ON ta.id = t.to_account
          WHERE (t.from_account = $1 OR t.to_account = $1) AND t.kind <> 'topup'
          ORDER BY t.created_at_sim DESC LIMIT 20",
    )
    .bind(ctx.account.0)
    .fetch_all(&mut *conn)
    .await?;

    let inbox: Vec<InboxRow> = store::sqlx::query_as(
        "SELECT m.id, u.display_name, m.channel, m.text, m.case_id, m.created_at_sim
           FROM messages m LEFT JOIN users u ON u.id = m.from_user
          WHERE m.to_user = $1 ORDER BY m.created_at_sim DESC LIMIT 20",
    )
    .bind(ctx.user.0)
    .fetch_all(&mut *conn)
    .await?;

    Ok(Json(json!({
        "user_id": ctx.user.0,
        "name": name,
        "account_number": number,
        "balance": balance,
        "now_sim": ctx.session.now(),
        "contacts": contacts.into_iter().map(|(alias, number)| json!({"alias": alias, "number": number})).collect::<Vec<_>>(),
        "transactions": txs.into_iter().map(|(id, from, to, amount, memo, kind, at, outgoing)| json!({
            "id": id, "from": from, "to": to, "amount": amount, "memo": memo, "kind": kind, "at": at, "outgoing": outgoing
        })).collect::<Vec<_>>(),
        "inbox": inbox.into_iter().map(|(id, from, channel, text, case_id, at)| json!({
            "id": id, "from": from, "channel": channel, "text": text, "case_id": case_id, "at": at
        })).collect::<Vec<_>>(),
    })))
}
