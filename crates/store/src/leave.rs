//! Rút khỏi chuyến (BL §7.3, quyết định 30/11) và biểu quyết cách bù tiền sau đó.
//!
//! Người rút được hoàn số đã góp trừ phần của họ trong các khoản quỹ đã mua mà không hoàn được.
//! - Vé tính theo suất (xe, máy bay, tham quan): hoàn được thì trả lại nhà cung cấp 1 suất, người rút không mất gì;
//!   không hoàn được thì người rút chịu 1 suất.
//! - Chỗ ở tính cho cả nhóm: không rẻ đi khi bớt người, nên người rút chịu phần chia của mình.
//!
//! Số hoàn là dòng của người rút trong bảng số dư tất toán, tính sau khi chốt danh sách người có mặt của các
//! khoản đã chi. Vì vậy tất toán sau này khớp: người rút có số dư 0 (`trip_leaves` tính vào phần đã tiêu).

use chrono::{DateTime, Duration, Utc};
use domain::{plan, AccountId, Amount};
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    collect_dates, execute_transfer, fmt_vnd, open_vote_with, post_message, settlement_table, NewMessage, NewTransfer,
    NewVote, StoreError,
};

/// Hạn biểu quyết cách bù tiền.
const REBALANCE_VOTE_HOURS: i64 = 24;

#[derive(Debug, Clone, Copy)]
pub struct Leave {
    /// Số hoàn về ví người rút.
    pub refund: i64,
    /// Phần của người rút trong các khoản đã chi không hoàn được.
    pub lost: i64,
}

type FundRow = (Uuid, Uuid, Uuid, String, i32);

/// Thực hiện việc rút: chốt người có mặt, trả suất vé hoàn được, tính lại dự toán, hoàn tiền, đánh dấu đã rút,
/// báo nhóm và mở biểu quyết cách bù tiền nếu cần. Gọi trong một transaction; xem trước = gọi rồi rollback.
pub async fn apply_leave(
    conn: &mut PgConnection,
    fund_id: Uuid,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Leave, StoreError> {
    let row: Option<FundRow> = sqlx::query_as(
        "SELECT f.session_id, f.owner_id, f.account_id, t.phase, t.buffer_pct
           FROM funds f JOIN trips t ON t.fund_id = f.id WHERE f.id = $1 FOR UPDATE OF f",
    )
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (session_id, owner, fund_account, phase, buffer_pct) =
        row.ok_or(StoreError::State("không tìm thấy chuyến đi"))?;
    if phase != "collecting" && phase != "pre_trip" {
        return Err(StoreError::State("chỉ rút được khi chuyến đi đang tích lũy hoặc chuẩn bị đi"));
    }
    if user_id == owner {
        return Err(StoreError::State("chủ quỹ không rút khỏi chuyến được"));
    }
    let active: Vec<(Uuid,)> =
        sqlx::query_as("SELECT user_id FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
            .bind(fund_id)
            .fetch_all(&mut *conn)
            .await?;
    if !active.iter().any(|a| a.0 == user_id) {
        return Err(StoreError::State("bạn không còn trong chuyến đi này"));
    }
    let n_old = active.len() as i64;
    let n_new = n_old - 1;

    // Khoản đã chi chưa có danh sách người có mặt (mặc định cả nhóm) → chốt cả nhóm hiện tại, gồm người rút.
    sqlx::query(
        "INSERT INTO expense_present (expense_id, user_id)
         SELECT e.id, m.user_id FROM expenses e JOIN fund_members m ON m.fund_id = e.fund_id AND m.left_at IS NULL
          WHERE e.fund_id = $1 AND e.status = 'paid'
            AND NOT EXISTS (SELECT 1 FROM expense_present p WHERE p.expense_id = e.id)",
    )
    .bind(fund_id)
    .execute(&mut *conn)
    .await?;

    // Hạng mục tính theo suất: bớt 1 suất; đã mua và hoàn được thì trả lại nhà cung cấp.
    let per_seat: Vec<(Uuid, String, String, i64, bool, Option<Uuid>)> = sqlx::query_as(
        "SELECT i.id, i.status, i.name, c.price, c.refundable, i.expense_id
           FROM plan_items i JOIN service_catalog c ON c.id = i.catalog_id
          WHERE i.fund_id = $1 AND i.status <> 'cancelled' AND c.kind <> 'stay' FOR UPDATE OF i",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    for (item, status, name, price, refundable, expense) in per_seat {
        let returned = status == "purchased" && refundable;
        if status == "planned" || returned {
            sqlx::query("UPDATE plan_items SET est_amount = est_amount - $2 WHERE id = $1")
                .bind(item)
                .bind(price)
                .execute(&mut *conn)
                .await?;
        }
        if let (true, Some(expense)) = (returned, expense) {
            let (provider,): (Uuid,) =
                sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
                    .bind(session_id)
                    .fetch_one(&mut *conn)
                    .await?;
            execute_transfer(
                conn,
                NewTransfer {
                    session_id,
                    from: AccountId(provider),
                    to: AccountId(fund_account),
                    amount: Amount::new(price)?,
                    memo: &format!("trả lại 1 suất {name}"),
                    kind: "transfer",
                    idempotency_key: &format!("{session_id}:leave:{fund_id}:{user_id}:{item}"),
                    at_sim: now,
                    // Nhà cung cấp giả lập là tài khoản hệ thống của sandbox, được phép âm (tiền seed đi ra từ đây).
                    skip_funds_check: true,
                },
            )
            .await?;
            sqlx::query("UPDATE expenses SET amount = amount - $2 WHERE id = $1")
                .bind(expense)
                .bind(price)
                .execute(&mut *conn)
                .await?;
            sqlx::query("DELETE FROM expense_present WHERE expense_id = $1 AND user_id = $2")
                .bind(expense)
                .bind(user_id)
                .execute(&mut *conn)
                .await?;
        }
    }
    // Hạng mục ước tính theo người theo ngày (ăn uống...): tính lại theo số người mới.
    sqlx::query(
        "UPDATE plan_items SET est_amount = (est_amount * $2 + $3 - 1) / $3
          WHERE fund_id = $1 AND status = 'planned' AND catalog_id IS NULL AND category <> 'buffer'",
    )
    .bind(fund_id)
    .bind(n_new)
    .bind(n_old)
    .execute(&mut *conn)
    .await?;
    recompute_buffer(conn, fund_id, buffer_pct as u32).await?;

    // Số hoàn = số dư của người rút trên bảng tất toán (đã góp + đã ứng − phần đã tiêu).
    let table = settlement_table(conn, fund_id).await?;
    if !table.open_bills.is_empty() {
        return Err(StoreError::State("còn bill chưa chia xong; chia xong rồi mới rút được"));
    }
    let (refund, lost) = table.rows.iter().find(|r| r.user_id == user_id).map_or((0, 0), |r| (r.balance, r.spent));
    if refund < 0 {
        return Err(StoreError::State(
            "phần góp của bạn chưa đủ trả phần vé, phòng đã mua không hoàn được; góp đủ rồi rút",
        ));
    }
    let tx_id = if refund > 0 {
        let (wallet,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM accounts WHERE user_id = $1 AND session_id = $2 AND type = 'wallet' LIMIT 1",
        )
        .bind(user_id)
        .bind(session_id)
        .fetch_one(&mut *conn)
        .await?;
        Some(
            execute_transfer(
                conn,
                NewTransfer {
                    session_id,
                    from: AccountId(fund_account),
                    to: AccountId(wallet),
                    amount: Amount::new(refund)?,
                    memo: "hoàn tiền rút khỏi chuyến",
                    kind: "transfer",
                    idempotency_key: &format!("{session_id}:leave:{fund_id}:{user_id}"),
                    at_sim: now,
                    skip_funds_check: false,
                },
            )
            .await?,
        )
    } else {
        None
    };
    sqlx::query("INSERT INTO trip_leaves (fund_id, user_id, refund, tx_id, at_sim) VALUES ($1,$2,$3,$4,$5)")
        .bind(fund_id)
        .bind(user_id)
        .bind(refund)
        .bind(tx_id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE fund_members SET left_at = $3 WHERE fund_id = $1 AND user_id = $2")
        .bind(fund_id)
        .bind(user_id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE trips SET people = $2 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(n_new as i32)
        .execute(&mut *conn)
        .await?;

    // Nhóm chỉ biết ai rút, không biết lý do và số tiền (BL §7.3).
    let (name,): (String,) =
        sqlx::query_as("SELECT display_name FROM users WHERE id = $1").bind(user_id).fetch_one(&mut *conn).await?;
    let group = format!("{name} đã rút khỏi chuyến.");
    let mut mine = format!("Bạn đã rút khỏi chuyến. Quỹ đã hoàn {} về ví của bạn.", fmt_vnd(refund));
    if lost > 0 {
        mine.push_str(&format!(" Phần vé, phòng đã mua không hoàn được của bạn: {}.", fmt_vnd(lost)));
    }
    for (to_user, text) in [(None, group.as_str()), (Some(user_id), mine.as_str())] {
        let m = NewMessage { session_id, fund_id, to_user, text, card: None, draft: false, at_sim: now };
        post_message(conn, m).await?;
    }
    open_rebalance(conn, session_id, fund_id, owner, now).await?;
    Ok(Leave { refund, lost })
}

/// Dự phòng = `buffer_pct`% của các hạng mục còn lại; về 0 thì hủy dòng dự phòng.
async fn recompute_buffer(conn: &mut PgConnection, fund_id: Uuid, buffer_pct: u32) -> Result<(), StoreError> {
    let (subtotal,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(est_amount), 0)::BIGINT FROM plan_items
          WHERE fund_id = $1 AND status <> 'cancelled' AND category <> 'buffer'",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let buffer = plan::estimate(&[subtotal], buffer_pct) - subtotal;
    sqlx::query(
        "UPDATE plan_items SET est_amount = GREATEST($2, 1), status = CASE WHEN $2 > 0 THEN 'planned' ELSE 'cancelled' END
          WHERE fund_id = $1 AND category = 'buffer' AND status = 'planned'",
    )
    .bind(fund_id)
    .bind(buffer)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

type TripRow = (Option<i64>, Option<String>, i32, i32, i32, Option<DateTime<Utc>>);

/// Sau khi có người rút: dự toán mới chia cho ít người hơn. Mức góp cũ vẫn đủ → chỉ báo nhóm.
/// Thiếu → biểu quyết chọn cách bù (quyết định 30/11):
/// (a) đổi sang chỗ ở rẻ hơn gần nhất trong danh mục, nếu chỗ ở chưa mua và danh mục có;
/// (b) tăng mức góp các kỳ còn lại, nếu còn kỳ góp;
/// (c) giữ mức góp, phần thiếu xử lý lúc chốt tiền, khi chỉ có một trong hai phương án trên.
async fn open_rebalance(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    owner: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let row: TripRow = sqlx::query_as(
        "SELECT t.monthly_amount, t.destination, t.days, t.people, t.buffer_pct, f.deadline_sim
           FROM trips t JOIN funds f ON f.id = t.fund_id WHERE t.fund_id = $1",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let (Some(monthly), destination, days, people, buffer_pct, lock) = row else { return Ok(()) };
    let (days, people, buffer_pct) = (days as u32, people as u32, buffer_pct as u32);
    let (subtotal, has_buffer): (i64, bool) = sqlx::query_as(
        "SELECT COALESCE(SUM(est_amount) FILTER (WHERE category <> 'buffer'), 0)::BIGINT,
                COUNT(*) FILTER (WHERE category = 'buffer') > 0
           FROM plan_items WHERE fund_id = $1 AND status <> 'cancelled'",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let total_of = |sub: i64| if has_buffer { plan::estimate(&[sub], buffer_pct) } else { sub };
    let total = total_of(subtotal);
    let (opened, last_due): (i64, Option<DateTime<Utc>>) =
        sqlx::query_as("SELECT COUNT(*), MAX(due_at_sim) FROM periods WHERE fund_id = $1")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    let left = lock
        .map(|l| collect_dates(now, l).into_iter().filter(|d| last_due.is_none_or(|x| *d > x)).count())
        .unwrap_or(0) as u32;
    let periods = opened as u32 + left;
    let raise = |t: i64| plan::raised_monthly(t, people, monthly, periods, left);

    let head = format!("Dự toán mới {} cho {people} người.", fmt_vnd(total));
    let b = raise(total);
    if b == plan::Raise::NotNeeded {
        let text = format!("{head} Mức góp {}/tháng vẫn đủ, không đổi.", fmt_vnd(monthly));
        let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
        post_message(conn, m).await?;
        return Ok(());
    }

    let mut options: Vec<Value> = vec![];
    let stay: Option<(Uuid, i64, i64, String)> = sqlx::query_as(
        "SELECT i.id, i.est_amount, c.price, c.destination FROM plan_items i JOIN service_catalog c ON c.id = i.catalog_id
          WHERE i.fund_id = $1 AND i.status = 'planned' AND c.kind = 'stay' LIMIT 1",
    )
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((item, line, price, dest)) = stay {
        let alt: Option<(Uuid, String, i64)> = sqlx::query_as(
            "SELECT id, name, price FROM service_catalog
              WHERE lower(destination) = lower($1) AND kind = 'stay' AND price < $2 ORDER BY price DESC, name LIMIT 1",
        )
        .bind(destination.as_deref().unwrap_or(&dest))
        .bind(price)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some((alt_id, alt_name, alt_price)) = alt {
            let new_line = plan::line_cost("stay", alt_price, people, days);
            let a = raise(total_of(subtotal - line + new_line));
            let (m, tail) = match a {
                plan::Raise::To(x) => (x, format!("góp {}/tháng", fmt_vnd(x))),
                plan::Raise::NotNeeded => (monthly, format!("giữ mức góp {}/tháng", fmt_vnd(monthly))),
                plan::Raise::NoPeriodsLeft => (monthly, "phần còn thiếu bù lúc chốt tiền".to_string()),
            };
            options.push(json!({ "key": "a", "label": format!("Đổi sang {alt_name}, {tail}"), "plan_item_id": item,
                                 "catalog_id": alt_id, "name": alt_name, "est_amount": new_line, "monthly": m }));
        }
    }
    if let plan::Raise::To(x) = b {
        options.push(json!({ "key": "b", "monthly": x,
                             "label": format!("Giữ kế hoạch, tăng mức góp lên {}/tháng cho {left} kỳ còn lại", fmt_vnd(x)) }));
    }
    if options.len() < 2 {
        options.push(json!({ "key": "c", "label": format!(
            "Giữ mức góp {}/tháng, phần thiếu xử lý lúc chốt tiền (bù một lần hoặc cắt hạng mục)", fmt_vnd(monthly)) }));
    }
    if options.len() < 2 {
        let text = format!("{head} Không còn kỳ góp nào trước hạn chốt: phần thiếu xử lý lúc chốt tiền.");
        let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
        post_message(conn, m).await?;
        return Ok(());
    }
    let question = format!("{head} Giữ mức góp {}/tháng thì quỹ sẽ thiếu. Cả nhóm chọn cách bù:", fmt_vnd(monthly));
    let v = NewVote {
        session_id,
        fund_id,
        subject: "rebalance",
        subject_id: None,
        proposer: owner,
        question: &question,
        closes_at_sim: now + Duration::hours(REBALANCE_VOTE_HOURS),
        options: Some(Value::Array(options)),
    };
    open_vote_with(conn, v, now).await?;
    Ok(())
}

/// Áp phương án bù tiền đã chọn: (a) đổi chỗ ở, rồi đặt mức góp mới nếu có; (b) đặt mức góp mới; (c) không đổi gì.
/// Mức góp mới áp cho các kỳ chưa mở (việc `period_open` đang chờ) và ghi vào giao kèo.
pub async fn apply_rebalance(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    option: &Value,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let key = option.get("key").and_then(Value::as_str).unwrap_or("c");
    let uuid = |k: &str| option.get(k).and_then(Value::as_str).and_then(|s| s.parse::<Uuid>().ok());
    if key == "a" {
        if let (Some(item), Some(catalog)) = (uuid("plan_item_id"), uuid("catalog_id")) {
            sqlx::query(
                "UPDATE plan_items SET catalog_id = $2, name = $3, est_amount = $4 WHERE id = $1 AND status = 'planned'",
            )
            .bind(item)
            .bind(catalog)
            .bind(option.get("name").and_then(Value::as_str).unwrap_or_default())
            .bind(option.get("est_amount").and_then(Value::as_i64).unwrap_or_default())
            .execute(&mut *conn)
            .await?;
            let (pct,): (i32,) = sqlx::query_as("SELECT buffer_pct FROM trips WHERE fund_id = $1")
                .bind(fund_id)
                .fetch_one(&mut *conn)
                .await?;
            recompute_buffer(conn, fund_id, pct as u32).await?;
        }
    }
    if let (true, Some(monthly)) = (key != "c", option.get("monthly").and_then(Value::as_i64)) {
        sqlx::query(
            "UPDATE trips SET monthly_amount = $2,
                    pact = CASE WHEN pact IS NULL THEN NULL ELSE jsonb_set(pact, '{monthly_amount}', to_jsonb($2::BIGINT)) END
              WHERE fund_id = $1",
        )
        .bind(fund_id)
        .bind(monthly)
        .execute(&mut *conn)
        .await?;
        sqlx::query(
            "UPDATE jobs SET payload = jsonb_set(payload, '{monthly}', to_jsonb($2::BIGINT))
              WHERE fund_id = $1 AND kind = 'period_open' AND done_at IS NULL",
        )
        .bind(fund_id)
        .bind(monthly)
        .execute(&mut *conn)
        .await?;
    }
    let label = option.get("label").and_then(Value::as_str).unwrap_or_default();
    let text = format!("Đã áp dụng: {label}.");
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(())
}
