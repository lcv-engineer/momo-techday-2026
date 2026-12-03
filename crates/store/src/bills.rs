//! Bill (BL §6.5, §7.6): ghi món đọc được, chia bill bằng `domain::bill`, báo nhóm, chi từ quỹ.
//!
//! Món và phần phụ đến dưới dạng JSON khuôn `ai::receipt::Receipt` (`merchant`, `total`, `extras`, `items`),
//! cả khi đọc bill (Lambda hoặc `api`) lẫn khi sửa tay, nên chỉ có một chỗ ghi.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use domain::{
    bill::{self, Bill, Item, Kind, Mode, Question, Share},
    threshold, AccountId, Amount, UserId,
};
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    balance, eligible_voters, execute_transfer, fmt_vnd, open_vote, post_message, same_payee_24h, schedule_job,
    spend_vote_hours, vn_time, NewMessage, NewTransfer, StoreError,
};

/// Món riêng chưa ai nhận sau 12 giờ → chia đều cho người có mặt (TS §7 `claim_timeout`).
pub const CLAIM_HOURS: i64 = 12;
/// Hai bill cùng quán, cùng tổng, gửi cách nhau tối đa 2 giờ → hỏi có trùng không (quyết định 30/11).
const DUPLICATE_SECS: i64 = 2 * 3600;

/// Thay toàn bộ món và phần phụ của khoản chi bằng `lines`. Món cũ bị xóa kèm người nhận / người loại.
pub async fn set_bill_lines(conn: &mut PgConnection, expense_id: Uuid, lines: &Value) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM expense_items WHERE expense_id = $1").bind(expense_id).execute(&mut *conn).await?;
    sqlx::query(
        "INSERT INTO expense_items (id, expense_id, name, qty, price, kind, pos)
         SELECT gen_random_uuid(), $1, left(btrim(e->>'name'), 200), (e->>'qty')::int, (e->>'price')::bigint,
                e->>'kind_guess', n
           FROM jsonb_array_elements(COALESCE($2->'items', '[]'::jsonb)) WITH ORDINALITY AS t(e, n)",
    )
    .bind(expense_id)
    .bind(lines)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE expenses SET
            merchant = COALESCE(NULLIF(left(btrim($2->>'merchant'), 200), ''), merchant),
            receipt_total = NULLIF(($2->>'total')::bigint, 0),
            vat = COALESCE(($2->'extras'->>'vat')::bigint, 0),
            service = COALESCE(($2->'extras'->>'service')::bigint, 0),
            discount = COALESCE(($2->'extras'->>'discount')::bigint, 0)
          WHERE id = $1",
    )
    .bind(expense_id)
    .bind(lines)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

type ExpenseRow = (i64, Option<i64>, i64, i64, i64, String, Option<DateTime<Utc>>);

/// Dựng bill để chia: món (kèm người nhận, người bị loại) theo thứ tự trên bill, người có mặt theo tên.
pub async fn load_bill(conn: &mut PgConnection, expense_id: Uuid) -> Result<(Bill, Mode), StoreError> {
    let (amount, receipt_total, vat, service, discount, split, closed): ExpenseRow = sqlx::query_as(
        "SELECT amount, receipt_total, vat, service, discount, split, claims_closed_at_sim FROM expenses WHERE id = $1",
    )
    .bind(expense_id)
    .fetch_one(&mut *conn)
    .await?;
    let rows: Vec<(Uuid, i32, i64, String)> =
        sqlx::query_as("SELECT id, qty, price, kind FROM expense_items WHERE expense_id = $1 ORDER BY pos, id")
            .bind(expense_id)
            .fetch_all(&mut *conn)
            .await?;
    let marks: Vec<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT c.item_id, c.user_id, true FROM item_claims c JOIN expense_items i ON i.id = c.item_id
          WHERE i.expense_id = $1
         UNION ALL
         SELECT x.item_id, x.user_id, false FROM item_exclusions x JOIN expense_items i ON i.id = x.item_id
          WHERE i.expense_id = $1",
    )
    .bind(expense_id)
    .fetch_all(&mut *conn)
    .await?;
    let present: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT p.user_id FROM expense_present p JOIN users u ON u.id = p.user_id
          WHERE p.expense_id = $1 ORDER BY u.display_name, u.id",
    )
    .bind(expense_id)
    .fetch_all(&mut *conn)
    .await?;

    let items = rows
        .into_iter()
        .map(|(id, qty, price, kind)| {
            let of = |claim: bool| -> Vec<UserId> {
                marks.iter().filter(|(i, _, c)| *i == id && *c == claim).map(|(_, u, _)| UserId(*u)).collect()
            };
            Item {
                id,
                qty: i64::from(qty),
                price,
                kind: if kind == "personal" { Kind::Personal } else { Kind::Shared },
                claimed: of(true),
                excluded: of(false),
            }
        })
        .collect();
    // `flat` (03/12): chia đều nguyên số tiền cho người có mặt, bỏ qua món (món đọc thiếu / lệch tổng).
    let flat = split == "flat";
    let bill = Bill {
        amount,
        receipt_total,
        vat,
        service,
        discount,
        items: if flat { vec![] } else { items },
        present: present.into_iter().map(|p| UserId(p.0)).collect(),
        claims_closed: closed.is_some(),
    };
    Ok((bill, if split == "items" { Mode::Items } else { Mode::Equal }))
}

/// Phần chia hiện tại của khoản chi, hoặc các câu cần hỏi lại.
pub async fn split_expense(
    conn: &mut PgConnection,
    expense_id: Uuid,
) -> Result<Result<Vec<Share>, Vec<Question>>, StoreError> {
    let (b, mode) = load_bill(conn, expense_id).await?;
    Ok(bill::split(&b, mode))
}

/// Kết quả đọc bill (từ Lambda qua worker, hoặc `api` gọi trực tiếp). `None` = không đọc được, nhập tay.
/// Chỉ ghi khi bill còn `reading`, nên kết quả đến muộn không đè lên món người dùng đã sửa.
pub async fn apply_receipt(
    conn: &mut PgConnection,
    receipt_id: Uuid,
    extracted: Option<&Value>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let row: Option<(Uuid, String, Uuid, Uuid, Uuid)> = sqlx::query_as(
        "SELECT e.id, r.extract_state, e.created_by, f.session_id, f.id
           FROM receipts r JOIN expenses e ON e.receipt_id = r.id JOIN funds f ON f.id = e.fund_id
          WHERE r.id = $1 FOR UPDATE OF r",
    )
    .bind(receipt_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((expense_id, state, creator, session_id, fund_id)) = row else { return Ok(()) };
    if state != "reading" {
        return Ok(());
    }
    match extracted {
        Some(v) => {
            sqlx::query("UPDATE receipts SET extracted = $2, extract_state = 'ai' WHERE id = $1")
                .bind(receipt_id)
                .bind(v)
                .execute(&mut *conn)
                .await?;
            set_bill_lines(conn, expense_id, v).await?;
            mark_duplicate(conn, expense_id, now).await?;
            recheck_threshold(conn, expense_id, now).await?;
        }
        None => {
            sqlx::query("UPDATE receipts SET extract_state = 'fallback' WHERE id = $1")
                .bind(receipt_id)
                .execute(&mut *conn)
                .await?;
            let text = "Mình chưa đọc được bill này. Bạn nhập các món ở màn Bill nhé (dữ liệu dự phòng).";
            let card = json!({ "type": "bill", "expense_id": expense_id });
            post_message(
                conn,
                NewMessage {
                    session_id,
                    fund_id,
                    to_user: Some(creator),
                    text,
                    card: Some(card),
                    draft: false,
                    at_sim: now,
                },
            )
            .await?;
            return Ok(());
        }
    }
    announce(conn, expense_id, now).await
}

/// Bill trùng (BL §7.6): cùng quỹ, cùng quán, cùng tổng, gửi cách nhau ≤ 2 giờ → ghi lại và hỏi nhóm (một lần).
pub async fn mark_duplicate(conn: &mut PgConnection, expense_id: Uuid, now: DateTime<Utc>) -> Result<(), StoreError> {
    type DupRow = (Uuid, String, DateTime<Utc>, String, i64, Uuid, Uuid);
    let dup: Option<DupRow> = sqlx::query_as(
        "SELECT d.id, u.display_name, d.created_at_sim, e.merchant, COALESCE(e.receipt_total, e.amount),
                f.session_id, f.id
           FROM expenses e
           JOIN expenses d ON d.fund_id = e.fund_id AND d.id <> e.id
           JOIN users u ON u.id = d.created_by
           JOIN funds f ON f.id = e.fund_id
          WHERE e.id = $1 AND e.duplicate_of IS NULL AND d.status <> 'cancelled' AND e.merchant <> ''
            AND lower(d.merchant) = lower(e.merchant)
            AND COALESCE(d.receipt_total, d.amount) = COALESCE(e.receipt_total, e.amount)
            AND abs(extract(epoch FROM d.created_at_sim - e.created_at_sim)) <= $2
          ORDER BY d.created_at_sim LIMIT 1",
    )
    .bind(expense_id)
    .bind(DUPLICATE_SECS as f64)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((other, who, at, merchant, total, session_id, fund_id)) = dup else { return Ok(()) };
    sqlx::query("UPDATE expenses SET duplicate_of = $2 WHERE id = $1")
        .bind(expense_id)
        .bind(other)
        .execute(&mut *conn)
        .await?;
    let text = format!(
        "Bill {merchant} {} giống bill {who} gửi lúc {}. Có phải cùng một bill không? Nếu trùng, người gửi sau bấm Hủy bill.",
        fmt_vnd(total),
        vn_time(at).format("%H:%M")
    );
    let card = json!({ "type": "bill_duplicate", "expense_id": expense_id, "duplicate_of": other });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(())
}

/// Báo nhóm phần chia của bill, hoặc điều cần hỏi lại; có món chưa ai nhận thì hẹn `claim_timeout`.
pub async fn announce(conn: &mut PgConnection, expense_id: Uuid, now: DateTime<Utc>) -> Result<(), StoreError> {
    let (merchant, amount, session_id, fund_id, closed): (String, i64, Uuid, Uuid, Option<DateTime<Utc>>) =
        sqlx::query_as(
            "SELECT e.merchant, e.amount, f.session_id, f.id, e.claims_closed_at_sim
               FROM expenses e JOIN funds f ON f.id = e.fund_id WHERE e.id = $1",
        )
        .bind(expense_id)
        .fetch_one(&mut *conn)
        .await?;
    let title = if merchant.is_empty() { "mới".to_string() } else { merchant };
    let (text, card) = match split_expense(conn, expense_id).await? {
        Ok(shares) => {
            let names = user_names(conn, session_id).await?;
            let list: Vec<String> = shares
                .iter()
                .map(|s| format!("{} {}", names.get(&s.user_id).map_or("?", String::as_str), fmt_vnd(s.amount)))
                .collect();
            let text = format!("Bill {title} {}: {}.", fmt_vnd(amount), list.join(", "));
            (text, json!({ "type": "bill", "expense_id": expense_id, "shares": shares }))
        }
        Err(questions) => {
            let items = item_names(conn, expense_id).await?;
            let asks: Vec<String> = questions.iter().map(|q| question_text(q, &items)).collect();
            if closed.is_none() && questions.iter().any(|q| matches!(q, Question::Unclaimed { .. })) {
                let pending: Option<(i32,)> = sqlx::query_as(
                    "SELECT 1 FROM jobs WHERE kind = 'claim_timeout' AND done_at IS NULL AND payload->>'expense_id' = $1",
                )
                .bind(expense_id.to_string())
                .fetch_optional(&mut *conn)
                .await?;
                if pending.is_none() {
                    let at = now + Duration::hours(CLAIM_HOURS);
                    schedule_job(
                        conn,
                        session_id,
                        Some(fund_id),
                        "claim_timeout",
                        at,
                        json!({ "expense_id": expense_id }),
                    )
                    .await?;
                }
            }
            let text = format!("Bill {title} {}: {}.", fmt_vnd(amount), asks.join("; "));
            (text, json!({ "type": "bill", "expense_id": expense_id, "questions": questions }))
        }
    };
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(())
}

/// Câu hỏi lại bằng lời cho một `Question`.
pub fn question_text(q: &Question, items: &HashMap<Uuid, String>) -> String {
    let name = |id: &Uuid| items.get(id).cloned().unwrap_or_else(|| "một món".into());
    match q {
        Question::NoItems => "chưa có món nào, nhập món ở màn Bill".into(),
        Question::NobodyPresent => "chưa có ai có mặt để chia".into(),
        Question::TotalMismatch { items_total, receipt_total } => format!(
            "tổng các món {} lệch tổng bill {}, sửa món ở màn Bill",
            fmt_vnd(*items_total),
            fmt_vnd(*receipt_total)
        ),
        Question::AmountMismatch { amount, receipt_total } => {
            format!(
                "số đã trả {} lệch tổng bill {} quá 1%, kiểm lại giúp mình",
                fmt_vnd(*amount),
                fmt_vnd(*receipt_total)
            )
        }
        Question::Unclaimed { item_id, units } => {
            format!("còn {units} phần {} chưa ai nhận, ai gọi thì bấm \u{201c}Của tôi\u{201d}", name(item_id))
        }
        Question::NobodyFor { item_id } => format!("{} không còn ai chia", name(item_id)),
    }
}

/// Tên hiển thị của mọi người trong sandbox.
pub async fn user_names(conn: &mut PgConnection, session_id: Uuid) -> Result<HashMap<Uuid, String>, StoreError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, display_name FROM users WHERE session_id = $1")
        .bind(session_id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().collect())
}

pub async fn item_names(conn: &mut PgConnection, expense_id: Uuid) -> Result<HashMap<Uuid, String>, StoreError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM expense_items WHERE expense_id = $1")
        .bind(expense_id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().collect())
}

/// `claim_timeout`: hết hạn nhận món, món chưa ai nhận chia đều cho người có mặt, báo lại nhóm.
pub async fn close_claims(conn: &mut PgConnection, expense_id: Uuid, now: DateTime<Utc>) -> Result<(), StoreError> {
    let done: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE expenses SET claims_closed_at_sim = $2
          WHERE id = $1 AND claims_closed_at_sim IS NULL AND status <> 'cancelled' RETURNING id",
    )
    .bind(expense_id)
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    if done.is_some() {
        announce(conn, expense_id, now).await?;
    }
    Ok(())
}

type PayRow = (Uuid, Uuid, Uuid, String, String, i64, String, bool, String);

/// Chi bill bằng tiền quỹ (sau khi chủ quỹ xác nhận hoặc nhóm biểu quyết thông qua). Trả `fund_id`.
/// Quỹ không đủ tiền → `StoreError::Ledger`; bill đã chi, đã hủy hoặc không phải quỹ trả → `StoreError::State`.
pub async fn pay_expense(conn: &mut PgConnection, expense_id: Uuid, now: DateTime<Utc>) -> Result<Uuid, StoreError> {
    let row: Option<PayRow> = sqlx::query_as(
        "SELECT f.id, f.session_id, f.account_id, e.payer, e.status, e.amount, e.merchant, e.swipe, u.display_name
           FROM expenses e JOIN funds f ON f.id = e.fund_id JOIN users u ON u.id = e.created_by
          WHERE e.id = $1 FOR UPDATE OF e",
    )
    .bind(expense_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (fund_id, session_id, fund_account, payer, status, amount, merchant, swipe, by_name) =
        row.ok_or(StoreError::State("không tìm thấy khoản chi"))?;
    if payer != "fund" || !matches!(status.as_str(), "draft" | "voting" | "approved") {
        return Err(StoreError::State("khoản chi đã chi, đã hủy hoặc không phải quỹ trả"));
    }
    let (merchant_account,): (Uuid,) =
        sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
            .bind(session_id)
            .fetch_one(&mut *conn)
            .await?;
    let memo = if merchant.is_empty() { "bill".to_string() } else { format!("bill {merchant}") };
    let tx_id = execute_transfer(
        conn,
        NewTransfer {
            session_id,
            from: AccountId(fund_account),
            to: AccountId(merchant_account),
            amount: Amount::new(amount)?,
            memo: &memo,
            kind: "transfer",
            idempotency_key: &format!("{session_id}:expense:{expense_id}"),
            at_sim: now,
            skip_funds_check: false,
        },
    )
    .await?;
    sqlx::query("UPDATE expenses SET status = 'paid', tx_id = $2 WHERE id = $1")
        .bind(expense_id)
        .bind(tx_id)
        .execute(&mut *conn)
        .await?;
    let text = if swipe {
        format!("{by_name} quẹt {} từ quỹ tại {merchant}.", fmt_vnd(amount))
    } else {
        format!("Đã chi {} từ quỹ cho {memo}.", fmt_vnd(amount))
    };
    let card = json!({ "type": "bill", "expense_id": expense_id });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(fund_id)
}

type RecheckRow = (Uuid, Uuid, Uuid, i64, String, String, String, bool, i32, i64, Uuid);

/// Bill quỹ trả vừa có tên quán (đọc bill hoặc sửa tay): cộng tiền quỹ đã chi cho quán đó trong 24 giờ
/// (chống chia nhỏ, BL §6.5). Vượt ngưỡng → bỏ proposal đang chờ chủ quỹ, chuyển sang biểu quyết (quyết định 30/11).
pub async fn recheck_threshold(
    conn: &mut PgConnection,
    expense_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let (fund_id, session_id, creator, amount, merchant, payer, status, transparent, pct, abs, account): RecheckRow =
        sqlx::query_as(
            "SELECT f.id, f.session_id, e.created_by, e.amount, e.merchant, e.payer, e.status, f.transparent,
                    f.vote_pct, f.vote_abs, f.account_id
               FROM expenses e JOIN funds f ON f.id = e.fund_id WHERE e.id = $1 FOR UPDATE OF e",
        )
        .bind(expense_id)
        .fetch_one(&mut *conn)
        .await?;
    if payer != "fund" || status != "draft" || !transparent || merchant.is_empty() {
        return Ok(());
    }
    let balance = balance(conn, AccountId(account)).await?;
    let same = same_payee_24h(conn, fund_id, &merchant, now).await?;
    if !threshold::needs_vote(amount, balance, i64::from(pct), abs, same) {
        return Ok(());
    }
    sqlx::query(
        "UPDATE proposals SET status = 'cancelled'
          WHERE intent = 'pay_expense' AND status = 'pending' AND payload->>'expense_id' = $1",
    )
    .bind(expense_id.to_string())
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE expenses SET status = 'voting' WHERE id = $1").bind(expense_id).execute(&mut *conn).await?;
    let hours = spend_vote_hours(conn, fund_id).await?;
    let question = format!(
        "Chi {} từ quỹ cho bill {merchant}? Cộng {} quỹ đã chi cho {merchant} trong 24 giờ qua là vượt ngưỡng, nên cả nhóm biểu quyết.",
        fmt_vnd(amount),
        fmt_vnd(same)
    );
    let closes = now + Duration::hours(hours);
    open_vote(conn, session_id, fund_id, "expense", Some(expense_id), creator, &question, closes, now).await?;
    Ok(())
}

/// Khoản ứng tiền túi trên ngưỡng: nhóm có 24 giờ để phản đối (BL §7.6).
pub const CONTEST_HOURS: i64 = 24;

/// Mở cửa sổ phản đối cho khoản ứng `expense_id`: ghi hạn, hẹn `contest_window`, báo nhóm.
pub async fn open_contest(conn: &mut PgConnection, expense_id: Uuid, now: DateTime<Utc>) -> Result<(), StoreError> {
    let until = now + Duration::hours(CONTEST_HOURS);
    let (fund_id, session_id, amount, who): (Uuid, Uuid, i64, String) = sqlx::query_as(
        "UPDATE expenses e SET contest_until_sim = $2 FROM funds f, users u
          WHERE e.id = $1 AND f.id = e.fund_id AND u.id = e.advanced_by
          RETURNING f.id, f.session_id, e.amount, u.display_name",
    )
    .bind(expense_id)
    .bind(until)
    .fetch_one(&mut *conn)
    .await?;
    schedule_job(conn, session_id, Some(fund_id), "contest_window", until, json!({ "expense_id": expense_id })).await?;
    let text = format!(
        "{who} ứng {} cho bill này. Khoản này vượt ngưỡng nên nhóm có 24 giờ để phản đối: thấy không đúng thì mở bill, \
         bấm Phản đối. Quá nửa người có quyền bầu phản đối thì {who} tự chịu khoản này, quỹ không tính.",
        fmt_vnd(amount)
    );
    let card = json!({ "type": "bill", "expense_id": expense_id });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(())
}

/// `user` phản đối khoản ứng: chỉ trong hạn, chỉ người có quyền bầu, không phải người ứng. Trả trạng thái khoản chi.
pub async fn object_advance(
    conn: &mut PgConnection,
    expense_id: Uuid,
    user: Uuid,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    type ContestRow = (Uuid, String, Option<Uuid>, Option<DateTime<Utc>>);
    let row: Option<ContestRow> =
        sqlx::query_as("SELECT fund_id, status, advanced_by, contest_until_sim FROM expenses WHERE id = $1 FOR UPDATE")
            .bind(expense_id)
            .fetch_optional(&mut *conn)
            .await?;
    let (fund_id, status, by, until) = row.ok_or(StoreError::State("không tìm thấy khoản chi"))?;
    let Some(until) = until else { return Err(StoreError::State("khoản này không mở phản đối")) };
    if status != "paid" || now >= until {
        return Err(StoreError::State("đã hết hạn phản đối"));
    }
    if by == Some(user) {
        return Err(StoreError::State("người ứng không phản đối khoản của chính mình"));
    }
    if !eligible_voters(conn, fund_id, "expense").await?.contains(&user) {
        return Err(StoreError::State("chỉ thành viên đã góp (hoặc đã xin góp muộn) mới được phản đối"));
    }
    sqlx::query(
        "INSERT INTO expense_objections (expense_id, user_id, at_sim) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(expense_id)
    .bind(user)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    settle_contest(conn, expense_id, now).await
}

/// Đếm phản đối; quá bán người có quyền bầu → `contested` (người ứng tự chịu), báo nhóm.
/// Gọi khi có phản đối mới và khi hết hạn (`contest_window`). Trả trạng thái khoản chi.
pub async fn settle_contest(
    conn: &mut PgConnection,
    expense_id: Uuid,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let row: Option<(Uuid, Uuid, String, i64, String)> = sqlx::query_as(
        "SELECT e.fund_id, f.session_id, e.status, e.amount, u.display_name
           FROM expenses e JOIN funds f ON f.id = e.fund_id JOIN users u ON u.id = e.advanced_by
          WHERE e.id = $1 AND e.contest_until_sim IS NOT NULL FOR UPDATE OF e",
    )
    .bind(expense_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, session_id, status, amount, who)) = row else { return Ok(String::new()) };
    if status != "paid" {
        return Ok(status);
    }
    let eligible = eligible_voters(conn, fund_id, "expense").await?;
    let (objections,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM expense_objections WHERE expense_id = $1 AND user_id = ANY($2)")
            .bind(expense_id)
            .bind(&eligible)
            .fetch_one(&mut *conn)
            .await?;
    if objections * 2 <= eligible.len() as i64 {
        return Ok(status);
    }
    sqlx::query("UPDATE expenses SET status = 'contested' WHERE id = $1").bind(expense_id).execute(&mut *conn).await?;
    let text =
        format!("Quá nửa nhóm phản đối khoản {who} ứng {}: {who} tự chịu khoản này, quỹ không tính.", fmt_vnd(amount));
    let card = json!({ "type": "bill", "expense_id": expense_id });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok("contested".into())
}
