//! Tất toán (BL §6.7, §7.7): bảng số dư từng người, xác nhận OK / Sai chỗ này, hoàn tiền.
//!
//! Đã góp = góp vào quỹ (qua nghĩa vụ góp) + tiền túi đã ứng (bill `paid` người trả là thành viên; bill
//! bị phản đối thì người ứng tự chịu nên bỏ ra). Đã tiêu = phần chia của mọi khoản chi `paid`
//! (`domain::bill::split`; khoản không có danh sách người có mặt, như dịch vụ mua bằng quỹ, chia đều cả nhóm).
//! Người còn thiếu góp trước, quỹ đủ trả mọi số dư dương thì mới hoàn (quyết định 30/11).

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use domain::{
    confirm::{self, Confirm, Readiness},
    settlement, AccountId, Amount, UserId,
};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    balance, execute_transfer, fmt_vnd, load_bill, new_pay_code, post_message, schedule_job, NewMessage, NewTransfer,
    StoreError,
};

/// Hạn xác nhận bảng số dư (BL §13 mặc định 48h).
pub const CONFIRM_HOURS: i64 = 48;

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub user_id: Uuid,
    pub name: String,
    /// Góp vào quỹ, chưa gồm tiền ứng.
    pub paid_in: i64,
    pub advanced: i64,
    pub contributed: i64,
    pub spent: i64,
    pub balance: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Table {
    pub rows: Vec<Row>,
    pub fund_balance: i64,
    /// Tiền mặt đã xác nhận, chủ quỹ đang giữ (không nằm trong số dư quỹ, BL §6.3).
    pub cash_held: i64,
    /// Tiền trong quỹ chưa gán cho ai (chuyển khoản không khớp mã). Khác 0 thì chưa tất toán được.
    pub unassigned: i64,
    /// Bill đã chi mà chưa chia được (còn câu hỏi lại).
    pub open_bills: Vec<Uuid>,
    /// Bill chưa chốt xác nhận (03/12): chưa tính vào bảng, chặn tất toán.
    pub pending_bills: Vec<Uuid>,
}

type FundRow = (Uuid, Uuid, Uuid, Option<Uuid>);

async fn fund(conn: &mut PgConnection, fund_id: Uuid) -> Result<FundRow, StoreError> {
    sqlx::query_as("SELECT session_id, owner_id, account_id, honoree_id FROM funds WHERE id = $1")
        .bind(fund_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StoreError::State("không tìm thấy quỹ"))
}

/// Thành viên còn trong quỹ (trừ người được tặng), xếp theo tên.
async fn members(conn: &mut PgConnection, fund_id: Uuid) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT m.user_id, u.display_name FROM fund_members m JOIN users u ON u.id = m.user_id JOIN funds f ON f.id = m.fund_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL AND m.user_id IS DISTINCT FROM f.honoree_id
          ORDER BY u.display_name, u.id",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// Bảng số dư tính từ dữ liệu hiện tại (không lưu lại, nên sửa bill là bảng đổi theo).
pub async fn settlement_table(conn: &mut PgConnection, fund_id: Uuid) -> Result<Table, StoreError> {
    let (_, _, account, _) = fund(conn, fund_id).await?;
    let members = members(conn, fund_id).await?;
    let paid_in: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT o.user_id, SUM(p.amount)::BIGINT FROM payments p JOIN obligations o ON o.id = p.obligation_id
          WHERE p.fund_id = $1 AND (p.source <> 'cash' OR p.cash_state = 'confirmed') GROUP BY o.user_id",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    // Bill chưa chốt xác nhận (03/12) chưa tính vào bảng: cả phần ứng lẫn phần chia, để Σ số dư vẫn khớp.
    let expenses: Vec<(Uuid, Option<Uuid>, i64, bool)> = sqlx::query_as(
        "SELECT id, advanced_by, amount, needs_confirm AND confirmed_at_sim IS NULL
           FROM expenses WHERE fund_id = $1 AND status = 'paid' ORDER BY created_at_sim, id",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;

    let everyone: Vec<UserId> = members.iter().map(|m| UserId(m.0)).collect();
    let mut advances = vec![];
    let mut shares = vec![];
    let mut open_bills = vec![];
    let mut pending_bills = vec![];
    // Tiền quỹ đã chi cho bill chưa chốt: đã rời quỹ nhưng chưa chia cho ai, cộng lại khi so Σ số dư với tiền quỹ.
    let mut pending_fund = 0;
    for (id, advanced_by, amount, pending) in expenses {
        if pending {
            pending_bills.push(id);
            if advanced_by.is_none() {
                pending_fund += amount;
            }
            continue;
        }
        let (mut bill, mode) = load_bill(conn, id).await?;
        if bill.present.is_empty() {
            bill.present = everyone.clone();
        }
        match domain::bill::split(&bill, mode) {
            Ok(s) => {
                // Tiền ứng chỉ tính khi bill đã chia được (03/12): bill chưa chia thì cả hai vế chưa vào bảng, không
                // làm lệch "tiền chưa gán người góp".
                if let Some(u) = advanced_by {
                    advances.push((UserId(u), amount));
                }
                shares.extend(s.into_iter().map(|s| (UserId(s.user_id), s.amount)))
            }
            Err(_) => open_bills.push(id),
        }
    }
    // Người đã rút khỏi chuyến: số quỹ đã hoàn cho họ tính như phần đã tiêu, nên số dư của họ về 0 (BL §7.3).
    let refunds: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT user_id, refund FROM trip_leaves WHERE fund_id = $1 AND refund > 0")
            .bind(fund_id)
            .fetch_all(&mut *conn)
            .await?;
    shares.extend(refunds.into_iter().map(|(u, r)| (UserId(u), r)));
    let contribs: Vec<(UserId, i64)> = paid_in.iter().map(|&(u, a)| (UserId(u), a)).collect();
    let mut names: HashMap<Uuid, String> = members.into_iter().collect();
    // Thành viên chưa góp, chưa tiêu vẫn có một dòng.
    let mut bs = settlement::balances(&contribs, &advances, &shares);
    for id in names.keys() {
        if !bs.iter().any(|b| b.user.0 == *id) {
            bs.push(settlement::Balance { user: UserId(*id), contributed: 0, spent: 0, balance: 0 });
        }
    }
    let missing: Vec<Uuid> = bs.iter().map(|b| b.user.0).filter(|u| !names.contains_key(u)).collect();
    if !missing.is_empty() {
        let extra: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, display_name FROM users WHERE id = ANY($1)")
            .bind(&missing)
            .fetch_all(&mut *conn)
            .await?;
        names.extend(extra);
    }
    let sum = |list: &[(UserId, i64)], u: Uuid| list.iter().filter(|x| x.0 .0 == u).map(|x| x.1).sum::<i64>();
    let mut rows: Vec<Row> = bs
        .into_iter()
        .map(|b| Row {
            user_id: b.user.0,
            name: names.get(&b.user.0).cloned().unwrap_or_default(),
            paid_in: sum(&contribs, b.user.0),
            advanced: sum(&advances, b.user.0),
            contributed: b.contributed,
            spent: b.spent,
            balance: b.balance,
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name).then(a.user_id.cmp(&b.user_id)));

    let fund_balance = balance(conn, AccountId(account)).await?;
    let (cash_held,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(amount), 0)::BIGINT FROM payments WHERE fund_id = $1 AND source = 'cash' AND cash_state = 'confirmed'",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    // Bất biến BL §7.7: Σ số dư = tiền quỹ còn lại (cộng tiền mặt chủ quỹ giữ).
    let unassigned = fund_balance + cash_held + pending_fund - rows.iter().map(|r| r.balance).sum::<i64>();
    Ok(Table { rows, fund_balance, cash_held, unassigned, open_bills, pending_bills })
}

/// Gửi (hoặc gửi lại) bảng số dư: xóa xác nhận cũ, đặt hạn 48h, nhắn riêng từng người bảng của họ.
pub async fn send_settlement(conn: &mut PgConnection, fund_id: Uuid, now: DateTime<Utc>) -> Result<(), StoreError> {
    let (session_id, ..) = fund(conn, fund_id).await?;
    let until = now + Duration::hours(CONFIRM_HOURS);
    sqlx::query("UPDATE funds SET status = 'confirming', settle_until_sim = $2 WHERE id = $1")
        .bind(fund_id)
        .bind(until)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM settlement_confirms WHERE fund_id = $1").bind(fund_id).execute(&mut *conn).await?;
    schedule_job(
        conn,
        session_id,
        Some(fund_id),
        "settle_confirm_timeout",
        until,
        json!({ "fund_id": fund_id, "until": until }),
    )
    .await?;
    let card = json!({ "type": "settlement", "fund_id": fund_id });
    post_message(
        conn,
        NewMessage {
            session_id,
            fund_id,
            to_user: None,
            text: "Bảng số dư đã gửi. Mỗi người xem phần của mình ở tab Tất toán và bấm OK hoặc \"Sai chỗ này\" trong 48 giờ; hết hạn mà không ai báo sai thì coi như đồng ý.",
            card: Some(card.clone()),
            draft: false,
            at_sim: now,
        },
    )
    .await?;
    let t = settlement_table(conn, fund_id).await?;
    for r in &t.rows {
        let tail = match r.balance {
            b if b > 0 => format!("Bạn được hoàn {}.", fmt_vnd(b)),
            b if b < 0 => format!("Bạn còn thiếu {}.", fmt_vnd(-b)),
            _ => "Bạn không nợ, quỹ không nợ bạn.".to_string(),
        };
        let text = format!(
            "Bảng của bạn: đã góp {} (gồm {} tiền ứng), đã tiêu {}. {tail}",
            fmt_vnd(r.contributed),
            fmt_vnd(r.advanced),
            fmt_vnd(r.spent)
        );
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(r.user_id),
            text: &text,
            card: Some(card.clone()),
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    Ok(())
}

/// Đủ xác nhận chưa (BL §6.7): mọi thành viên OK, hoặc hết hạn mà không ai báo sai.
pub async fn settlement_readiness(
    conn: &mut PgConnection,
    fund_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Readiness, StoreError> {
    let (until,): (Option<DateTime<Utc>>,) =
        sqlx::query_as("SELECT settle_until_sim FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
    let n = members(conn, fund_id).await?.len();
    let rows: Vec<(String,)> = sqlx::query_as("SELECT status FROM settlement_confirms WHERE fund_id = $1")
        .bind(fund_id)
        .fetch_all(&mut *conn)
        .await?;
    let confirms: Vec<Confirm> =
        rows.iter().map(|(s,)| if s == "dispute" { Confirm::Dispute } else { Confirm::Ok }).collect();
    Ok(confirm::ready(n, &confirms, until.is_some_and(|u| now >= u)))
}

/// Ghi xác nhận của chính người gọi. Báo sai → nhắn chủ quỹ kèm ghi chú. Vừa đủ xác nhận → nhắn chủ quỹ.
pub async fn confirm_settlement(
    conn: &mut PgConnection,
    fund_id: Uuid,
    user: Uuid,
    dispute: bool,
    note: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Readiness, StoreError> {
    let (session_id, owner, ..) = fund(conn, fund_id).await?;
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM funds WHERE id = $1 FOR UPDATE").bind(fund_id).fetch_one(&mut *conn).await?;
    if status != "confirming" {
        return Err(StoreError::State("quỹ chưa gửi bảng số dư hoặc đã tất toán"));
    }
    if !members(conn, fund_id).await?.iter().any(|m| m.0 == user) {
        return Err(StoreError::State("chỉ thành viên quỹ xác nhận được"));
    }
    sqlx::query(
        "INSERT INTO settlement_confirms (fund_id, user_id, status, note, at_sim) VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (fund_id, user_id) DO UPDATE SET status = EXCLUDED.status, note = EXCLUDED.note, at_sim = EXCLUDED.at_sim",
    )
    .bind(fund_id)
    .bind(user)
    .bind(if dispute { "dispute" } else { "ok" })
    .bind(note)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    let ready = settlement_readiness(conn, fund_id, now).await?;
    let text = if dispute {
        let (name,): (String,) =
            sqlx::query_as("SELECT display_name FROM users WHERE id = $1").bind(user).fetch_one(&mut *conn).await?;
        Some(format!(
            "{name} báo sai bảng số dư: \"{}\". Sửa khoản liên quan rồi bấm \"Gửi lại bảng\" ở tab Tất toán.",
            note.unwrap_or("")
        ))
    } else if ready == Readiness::Ready {
        Some(
            "Mọi người đã xác nhận bảng số dư. Người thiếu góp bù xong là mình tự hoàn tiền dư về ví từng người."
                .to_string(),
        )
    } else {
        None
    };
    if let Some(text) = text {
        let card = json!({ "type": "settlement", "fund_id": fund_id });
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(owner),
            text: &text,
            card: Some(card),
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    if ready == Readiness::Ready {
        try_auto_settle(conn, fund_id, now, true).await?;
    }
    Ok(ready)
}

/// Tự tất toán (quyết định 03/12): đủ xác nhận, không còn bill chưa chia, tiền quỹ khớp bảng → agent tự làm bước trả
/// thay chủ quỹ. `first` = lần đầu đủ xác nhận: mở khoản góp bù cho người thiếu (nhắn riêng kèm mã góp) hoặc hoàn tiền
/// luôn nếu không ai thiếu. Các lần sau (sau mỗi khoản góp vào quỹ) chỉ chạy khi không còn ai thiếu, để hoàn tiền dư về
/// ví ngay khi người cuối cùng góp bù xong mà không nhắn lại người thiếu.
pub async fn try_auto_settle(
    conn: &mut PgConnection,
    fund_id: Uuid,
    now: DateTime<Utc>,
    first: bool,
) -> Result<Option<Settled>, StoreError> {
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM funds WHERE id = $1").bind(fund_id).fetch_one(&mut *conn).await?;
    if status != "confirming" || settlement_readiness(conn, fund_id, now).await? != Readiness::Ready {
        return Ok(None);
    }
    let t = settlement_table(conn, fund_id).await?;
    if !t.open_bills.is_empty() || !t.pending_bills.is_empty() || t.unassigned != 0 {
        return Ok(None);
    }
    if !first {
        let deferred: Vec<(Uuid,)> =
            sqlx::query_as("SELECT user_id FROM carry_choices WHERE fund_id = $1 AND kind = 'defer'")
                .bind(fund_id)
                .fetch_all(&mut *conn)
                .await?;
        if t.rows.iter().any(|r| r.balance < 0 && !deferred.iter().any(|d| d.0 == r.user_id)) {
            return Ok(None);
        }
    }
    settle_fund(conn, fund_id, now).await.map(Some)
}

#[derive(Debug, Clone, Serialize)]
pub struct Payout {
    pub user_id: Uuid,
    pub name: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Settled {
    /// Đã hoàn tiền, quỹ đóng.
    Done { payouts: Vec<Payout>, owner_extra: i64 },
    /// Còn người phải góp (người thiếu, hoặc chủ quỹ nộp lại tiền mặt đang giữ); đã nhắn riêng kèm mã góp.
    Waiting { owing: Vec<Payout> },
}

/// Số hoàn cho từng người: làm tròn xuống 1.000đ, phần lẻ vào phần của chủ quỹ (BL §6.7).
/// Trả `(payouts không gồm chủ quỹ, phần của chủ quỹ)`; phần chủ quỹ âm = chủ quỹ phải nộp lại tiền mặt đang giữ.
fn plan_payouts(rows: &[Row], owner: Uuid, fund_balance: i64) -> (Vec<Payout>, i64) {
    let others: Vec<Payout> = rows
        .iter()
        .filter(|r| r.user_id != owner && r.balance > 0)
        .map(|r| Payout { user_id: r.user_id, name: r.name.clone(), amount: r.balance / 1_000 * 1_000 })
        .collect();
    let owner_part = fund_balance - others.iter().map(|p| p.amount).sum::<i64>();
    (others, owner_part)
}

/// Chủ quỹ bấm "Tất toán" khi đã đủ xác nhận. Còn người thiếu → tạo kỳ góp phần thiếu, nhắn riêng, trả `Waiting`.
pub async fn settle_fund(conn: &mut PgConnection, fund_id: Uuid, now: DateTime<Utc>) -> Result<Settled, StoreError> {
    let (session_id, owner, account, _) = fund(conn, fund_id).await?;
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM funds WHERE id = $1 FOR UPDATE").bind(fund_id).fetch_one(&mut *conn).await?;
    if status != "confirming" {
        return Err(StoreError::State("quỹ chưa gửi bảng số dư hoặc đã tất toán"));
    }
    match settlement_readiness(conn, fund_id, now).await? {
        Readiness::Ready => {}
        Readiness::Waiting => return Err(StoreError::State("chưa đủ xác nhận: đợi mọi người bấm OK hoặc hết 48 giờ")),
        Readiness::Disputed => return Err(StoreError::State("có người báo sai: sửa rồi gửi lại bảng")),
    }
    let t = settlement_table(conn, fund_id).await?;
    if !t.open_bills.is_empty() {
        return Err(StoreError::State("còn bill chưa chia xong"));
    }
    if !t.pending_bills.is_empty() {
        return Err(StoreError::State("còn bill chờ mọi người xác nhận"));
    }
    if t.unassigned != 0 {
        return Err(StoreError::State("còn tiền trong quỹ chưa gán người góp"));
    }

    // Tiền sang chuyến sau: người giữ không được hoàn; người trừ vào chuyến sau không phải góp ngay,
    // nếu tiền giữ đủ bù (không đủ thì coi như không chọn trừ).
    let choices: Vec<(Uuid, String)> = sqlx::query_as("SELECT user_id, kind FROM carry_choices WHERE fund_id = $1")
        .bind(fund_id)
        .fetch_all(&mut *conn)
        .await?;
    let chose = |u: Uuid, k: &str| choices.iter().any(|c| c.0 == u && c.1 == k);
    let keepers: Vec<&Row> = t.rows.iter().filter(|r| r.balance > 0 && chose(r.user_id, "keep")).collect();
    let mut deferrers: Vec<&Row> = t.rows.iter().filter(|r| r.balance < 0 && chose(r.user_id, "defer")).collect();
    let kept: i64 = keepers.iter().filter(|r| r.user_id != owner).map(|r| r.balance).sum();
    let owner_keeps = keepers.iter().any(|r| r.user_id == owner);
    let deferred: i64 = deferrers.iter().map(|r| -r.balance).sum();
    if deferred
        > kept + if owner_keeps { t.rows.iter().find(|r| r.user_id == owner).map_or(0, |r| r.balance) } else { 0 }
    {
        deferrers.clear();
    }
    let deferred: i64 = deferrers.iter().map(|r| -r.balance).sum();
    let deferred_ids: Vec<Uuid> = deferrers.iter().map(|r| r.user_id).collect();
    let keeper_ids: Vec<Uuid> = keepers.iter().map(|r| r.user_id).collect();

    let mut owing: Vec<Payout> = t
        .rows
        .iter()
        .filter(|r| r.user_id != owner && r.balance < 0 && !deferred_ids.contains(&r.user_id))
        .map(|r| Payout { user_id: r.user_id, name: r.name.clone(), amount: -r.balance })
        .collect();
    let paid_rows: Vec<Row> =
        t.rows.iter().filter(|r| !keeper_ids.contains(&r.user_id) || r.user_id == owner).cloned().collect();
    let (others, owner_part) = plan_payouts(&paid_rows, owner, t.fund_balance - (kept - deferred));
    if owing.is_empty() && owner_part < 0 {
        let name = t.rows.iter().find(|r| r.user_id == owner).map(|r| r.name.clone()).unwrap_or_default();
        owing.push(Payout { user_id: owner, name, amount: -owner_part });
    }
    if !owing.is_empty() {
        open_shortfall(conn, session_id, fund_id, owner, &owing, now).await?;
        return Ok(Settled::Waiting { owing });
    }

    let mut payouts = others;
    let owner_rounded = t.rows.iter().find(|r| r.user_id == owner).map_or(0, |r| r.balance.max(0) / 1_000 * 1_000);
    // Ghi số giữ / số trừ để quỹ chuyến sau dùng.
    for r in &keepers {
        let amount = if r.user_id == owner { owner_part } else { r.balance };
        if amount > 0 {
            sqlx::query("UPDATE carry_choices SET amount = $3 WHERE fund_id = $1 AND user_id = $2")
                .bind(fund_id)
                .bind(r.user_id)
                .bind(amount)
                .execute(&mut *conn)
                .await?;
        }
    }
    for r in &deferrers {
        sqlx::query("UPDATE carry_choices SET amount = $3 WHERE fund_id = $1 AND user_id = $2")
            .bind(fund_id)
            .bind(r.user_id)
            .bind(-r.balance)
            .execute(&mut *conn)
            .await?;
    }
    let owner_part = if owner_keeps { 0 } else { owner_part };
    if owner_part > 0 {
        let name = t.rows.iter().find(|r| r.user_id == owner).map(|r| r.name.clone()).unwrap_or_default();
        payouts.push(Payout { user_id: owner, name, amount: owner_part });
    }
    for p in &payouts {
        let (wallet,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM accounts WHERE user_id = $1 AND session_id = $2 AND type = 'wallet' LIMIT 1",
        )
        .bind(p.user_id)
        .bind(session_id)
        .fetch_one(&mut *conn)
        .await?;
        execute_transfer(
            conn,
            NewTransfer {
                session_id,
                from: AccountId(account),
                to: AccountId(wallet),
                amount: Amount::new(p.amount)?,
                memo: "hoàn tiền tất toán",
                kind: "transfer",
                idempotency_key: &format!("{session_id}:settle:{fund_id}:{}", p.user_id),
                at_sim: now,
                skip_funds_check: false,
            },
        )
        .await?;
        let text = format!("Quỹ đã hoàn {} về ví của bạn.", fmt_vnd(p.amount));
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(p.user_id),
            text: &text,
            card: None,
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    sqlx::query("UPDATE funds SET status = 'closed' WHERE id = $1").bind(fund_id).execute(&mut *conn).await?;
    sqlx::query("UPDATE trips SET phase = 'closed' WHERE fund_id = $1").bind(fund_id).execute(&mut *conn).await?;
    let owner_extra = (owner_part - owner_rounded).max(0);
    let mut text =
        format!("Đã tất toán: hoàn {} cho {} người.", fmt_vnd(payouts.iter().map(|p| p.amount).sum()), payouts.len());
    if owner_extra > 0 {
        text.push_str(&format!(
            " Phần lẻ {} do làm tròn xuống 1.000đ cộng vào phần của chủ quỹ.",
            fmt_vnd(owner_extra)
        ));
    }
    let reserved = crate::balance(conn, AccountId(account)).await?;
    if reserved > 0 {
        text.push_str(&format!(" Giữ {} cho chuyến sau theo lựa chọn của từng người.", fmt_vnd(reserved)));
    }
    text.push_str(" Xem báo cáo và Trip Wrapped ở tab Tất toán.");
    let card = json!({ "type": "settlement", "fund_id": fund_id });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(Settled::Done { payouts, owner_extra })
}

/// Kỳ góp "phần thiếu khi tất toán": mỗi người còn nợ một nghĩa vụ (người đã có nghĩa vụ chưa góp xong thì giữ),
/// nhắn riêng kèm số tiền. Người khác không biết ai thiếu (BL D3, §7.8).
async fn open_shortfall(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    owner: Uuid,
    owing: &[Payout],
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let (no,): (i32,) = sqlx::query_as("SELECT COALESCE(MAX(no), 0) + 1 FROM periods WHERE fund_id = $1")
        .bind(fund_id)
        .fetch_one(&mut *conn)
        .await?;
    let due = now + Duration::hours(CONFIRM_HOURS);
    let mut period_id: Option<Uuid> = None;
    for o in owing {
        // Còn khoản góp phần thiếu chưa xong thì góp nốt khoản đó, không mở thêm.
        let (open,): (bool,) = sqlx::query_as(&format!(
            "SELECT EXISTS (SELECT 1 FROM obligations o JOIN periods pe ON pe.id = o.period_id
                             WHERE pe.fund_id = $1 AND pe.shortfall AND o.user_id = $2 AND o.parent_id IS NULL
                               AND o.amount_due > {})",
            crate::PAID_SQL
        ))
        .bind(fund_id)
        .bind(o.user_id)
        .fetch_one(&mut *conn)
        .await?;
        if !open {
            let pid = match period_id {
                Some(p) => p,
                None => {
                    let p = Uuid::new_v4();
                    sqlx::query(
                        "INSERT INTO periods (id, fund_id, no, due_at_sim, shortfall) VALUES ($1,$2,$3,$4,true)",
                    )
                    .bind(p)
                    .bind(fund_id)
                    .bind(no)
                    .bind(due)
                    .execute(&mut *conn)
                    .await?;
                    period_id = Some(p);
                    p
                }
            };
            sqlx::query(
                "INSERT INTO obligations (id, period_id, user_id, amount_due, due_at_sim, pay_code) VALUES ($1,$2,$3,$4,$5,$6)",
            )
            .bind(Uuid::new_v4())
            .bind(pid)
            .bind(o.user_id)
            .bind(o.amount)
            .bind(due)
            .bind(new_pay_code())
            .execute(&mut *conn)
            .await?;
        }
        let text = if o.user_id == owner {
            format!(
                "Để hoàn đủ cho mọi người, quỹ cần thêm {}: phần tiền mặt bạn đang giữ. Góp vào quỹ ở tab Quỹ rồi bấm Tất toán lại.",
                fmt_vnd(o.amount)
            )
        } else {
            format!("Sau chuyến đi bạn còn thiếu {}. Góp ở tab Quỹ để nhóm được hoàn tiền.", fmt_vnd(o.amount))
        };
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(o.user_id),
            text: &text,
            card: None,
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    let text = "Còn khoản góp sau chuyến đi chưa vào đủ. Quỹ sẽ hoàn tiền khi đã đủ.";
    let m = NewMessage { session_id, fund_id, to_user: Some(owner), text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(())
}

/// Góp thêm giữa chuyến (quyết định 03/12): người đang thiếu (số dư âm) bấm "Góp thêm ngay" → một khoản góp đúng bằng
/// phần thiếu, trong kỳ "phần thiếu" của quỹ (cùng kỳ tất toán dùng); đã có khoản chưa góp xong thì dùng lại, số tiền
/// cập nhật theo số dư hiện tại. Trả id khoản góp để trả bằng ví như mọi kỳ góp.
pub async fn open_top_up(
    conn: &mut PgConnection,
    fund_id: Uuid,
    user_id: Uuid,
    amount: i64,
    now: DateTime<Utc>,
) -> Result<Uuid, StoreError> {
    if amount <= 0 {
        return Err(StoreError::State("bạn không thiếu tiền quỹ"));
    }
    let open: Option<(Uuid, i64)> = sqlx::query_as(&format!(
        "SELECT o.id, ({})::BIGINT FROM obligations o JOIN periods pe ON pe.id = o.period_id
          WHERE pe.fund_id = $1 AND pe.shortfall AND o.user_id = $2 AND o.parent_id IS NULL
            AND o.amount_due > {} ORDER BY pe.no DESC LIMIT 1",
        crate::PAID_SQL,
        crate::PAID_SQL
    ))
    .bind(fund_id)
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((id, paid)) = open {
        sqlx::query("UPDATE obligations SET amount_due = $2 WHERE id = $1")
            .bind(id)
            .bind(paid + amount)
            .execute(&mut *conn)
            .await?;
        return Ok(id);
    }
    let (no,): (i32,) = sqlx::query_as("SELECT COALESCE(MAX(no), 0) + 1 FROM periods WHERE fund_id = $1")
        .bind(fund_id)
        .fetch_one(&mut *conn)
        .await?;
    let due = now + Duration::hours(CONFIRM_HOURS);
    let pid = Uuid::new_v4();
    sqlx::query("INSERT INTO periods (id, fund_id, no, due_at_sim, shortfall) VALUES ($1,$2,$3,$4,true)")
        .bind(pid)
        .bind(fund_id)
        .bind(no)
        .bind(due)
        .execute(&mut *conn)
        .await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO obligations (id, period_id, user_id, amount_due, due_at_sim, pay_code) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(pid)
    .bind(user_id)
    .bind(amount)
    .bind(due)
    .bind(new_pay_code())
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u128, balance: i64) -> Row {
        Row {
            user_id: Uuid::from_u128(id),
            name: String::new(),
            paid_in: 0,
            advanced: 0,
            contributed: 0,
            spent: 0,
            balance,
        }
    }

    #[test]
    fn rounding_remainder_goes_to_owner() {
        // BL §6.7: 300.000 chia 9 người ≈ 33.333 → 33.000, phần lẻ vào phần của chủ quỹ.
        let owner = 1;
        let rows: Vec<Row> = (1..=9).map(|i| row(i, if i == 1 { 33_336 } else { 33_333 })).collect();
        let (others, owner_part) = plan_payouts(&rows, Uuid::from_u128(owner), 300_000);
        assert_eq!(others.len(), 8);
        assert!(others.iter().all(|p| p.amount == 33_000));
        assert_eq!(owner_part, 300_000 - 8 * 33_000);
    }

    #[test]
    fn owner_holding_cash_must_pay_back() {
        // Chủ quỹ giữ 500k tiền mặt nên quỹ chỉ có 200k, B được hoàn 400k → chủ quỹ nộp lại 200k.
        let rows = vec![row(1, 300_000), row(2, 400_000)];
        let (_, owner_part) = plan_payouts(&rows, Uuid::from_u128(1), 200_000);
        assert_eq!(owner_part, -200_000);
    }
}
