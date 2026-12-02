//! Tạo sandbox cho từng giám khảo, seed dữ liệu demo, tua đồng hồ.

use axum::{body::Bytes, extract::State, Json};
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
            idempotency_key: &key,
            at_sim: at,
            skip_funds_check: kind == "topup",
        },
    )
    .await?;
    Ok(())
}

/// `POST /sandbox`: mỗi giám khảo bấm một nút là có bộ dữ liệu riêng, không cần đăng ký.
/// `POST /sandbox` body (không bắt buộc): `{"group": "owner_only"}` = nhóm mới chỉ có chủ quỹ (An), chủ quỹ tự thêm
/// từng người (demo, quyết định 02/12); bỏ trống = cả 5 người đã ở trong nhóm (smoke test, phiên cũ).
#[derive(Deserialize, Default)]
pub struct CreateSandboxReq {
    #[serde(default)]
    group: Option<String>,
}

pub async fn create(State(state): State<AppState>, body: Bytes) -> ApiResult<Json<CreatedSandbox>> {
    // Body rỗng = bỏ trống (web cũ gửi POST không body kèm Content-Type JSON; Option<Json<_>> của axum 0.8 trả 400 cho ca đó).
    let req: CreateSandboxReq = if body.is_empty() {
        CreateSandboxReq::default()
    } else {
        serde_json::from_slice(&body).map_err(|e| ApiError::BadRequest(e.to_string()))?
    };
    let owner_only = req.group.as_deref() == Some("owner_only");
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

    // Nhóm 5 người giống ví dụ chuyến đi trong business-logic-thu-quy-ai.md §7.7.
    let seeds = [
        Seed {
            name: "Quỹ hệ thống",
            kind: "system",
            role: "system",
            is_bot: true,
            number: "SYS-0000",
            account_type: "system",
        },
        Seed {
            name: "An",
            kind: "personal",
            role: "member",
            is_bot: false,
            number: "0901000001",
            account_type: "wallet",
        },
        Seed {
            name: "Bình",
            kind: "personal",
            role: "member",
            is_bot: false,
            number: "0901000002",
            account_type: "wallet",
        },
        Seed {
            name: "Chi",
            kind: "personal",
            role: "member",
            is_bot: false,
            number: "0901000003",
            account_type: "wallet",
        },
        Seed {
            name: "Dũng",
            kind: "personal",
            role: "member",
            is_bot: false,
            number: "0901000004",
            account_type: "wallet",
        },
        Seed {
            name: "Én",
            kind: "personal",
            role: "member",
            is_bot: false,
            number: "0901000005",
            account_type: "wallet",
        },
    ];
    let mut ids = Vec::with_capacity(seeds.len());
    for s in &seeds {
        ids.push(create_user(&mut tx, session_id, now, s).await?);
    }
    let (_, sys) = ids[0];
    for &(_, member) in &ids[1..] {
        seed_transfer(&mut tx, session_id, sys, member, 10_000_000, "Nạp tiền", "topup", now - Duration::days(30))
            .await?;
    }
    // Nhóm: An (người đầu tiên) tạo nhóm nên là chủ quỹ; những người khác vào nhóm ngay, hoặc chờ chủ quỹ thêm.
    for (i, &(user, _)) in ids[1..].iter().enumerate() {
        if i > 0 && owner_only {
            continue;
        }
        store::sqlx::query("INSERT INTO group_members (session_id, user_id, role, added_at_sim) VALUES ($1,$2,$3,$4)")
            .bind(session_id)
            .bind(user.0)
            .bind(if i == 0 { "owner" } else { "member" })
            .bind(now)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    let users = seeds
        .iter()
        .zip(ids.iter())
        .filter(|(s, _)| s.role == "member")
        .map(|(s, (u, _))| SeededUser {
            id: u.0,
            name: s.name.to_string(),
            role: s.role,
            account_number: s.number.to_string(),
        })
        .collect();
    Ok(Json(CreatedSandbox { token, session_id, users }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockReq {
    hours: i64,
}

/// `POST /sandbox/clock`: tua đồng hồ sandbox để thấy các bước theo lịch (nhắc góp, hạn chót).
pub async fn advance_clock(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<ClockReq>,
) -> ApiResult<Json<Value>> {
    // Du lịch cần tua theo tháng (tech spec §1): tối đa 90 ngày mỗi lần.
    if !(1..=24 * 90).contains(&req.hours) {
        return Err(ApiError::BadRequest("hours phải trong khoảng 1..2160".into()));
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
type InboxRow = (Uuid, Option<String>, String, String, DateTime<Utc>);

/// `GET /me`: số dư, giao dịch gần đây, hộp thư, theo vai đang đóng.
pub async fn me(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let balance = store::balance(&mut conn, ctx.account).await?;

    let (name, number): (String, String) = store::sqlx::query_as(
        "SELECT u.display_name, a.number FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.id = $1",
    )
    .bind(ctx.account.0)
    .fetch_one(&mut *conn)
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
        "SELECT m.id, u.display_name, m.channel, m.text, m.created_at_sim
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
        "transactions": txs.into_iter().map(|(id, from, to, amount, memo, kind, at, outgoing)| json!({
            "id": id, "from": from, "to": to, "amount": amount, "memo": memo, "kind": kind, "at": at, "outgoing": outgoing
        })).collect::<Vec<_>>(),
        "inbox": inbox.into_iter().map(|(id, from, channel, text, at)| json!({
            "id": id, "from": from, "channel": channel, "text": text, "at": at
        })).collect::<Vec<_>>(),
    })))
}
