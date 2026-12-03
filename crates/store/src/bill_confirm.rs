//! Xác nhận bill (quyết định 03/12): người trả (quỹ hay tiền túi) gửi bill, mọi người có tên trong bill (trừ người gửi)
//! xác nhận. "Đúng"; "Tôi không dùng" → bỏ phần của mình, chia lại cho người còn lại; "Bill sai" → mở phiếu cả nhóm
//! (giữ bill / bỏ phần người báo sai / người gửi tự chịu), hòa thì chủ quỹ quyết. 6 giờ chưa bấm thì hỏi lại, 12 giờ
//! chưa bấm coi như đồng ý. Bill chỉ tính vào số dư khi đã chốt (`confirmed_at_sim`).

use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{fmt_vnd, open_vote_with, post_message, schedule_job, spend_vote_hours, NewMessage, NewVote, StoreError};

/// Quá hạn này mà chưa bấm thì coi như đồng ý.
pub const BILL_CONFIRM_HOURS: i64 = 12;
/// Chưa bấm sau chừng này thì agent hỏi lại riêng.
const REMIND_HOURS: i64 = 6;

/// Câu trả lời của một người cho bill.
pub enum BillAnswer<'a> {
    Ok,
    NotMine,
    Wrong(&'a str),
}

type Head = (Uuid, Uuid, Uuid, String, i64, String);

/// session, fund, người gửi, tên quán, số tiền, tên người gửi.
async fn head(conn: &mut PgConnection, expense_id: Uuid) -> Result<Head, StoreError> {
    Ok(sqlx::query_as(
        "SELECT f.session_id, f.id, e.created_by, e.merchant, e.amount, u.display_name
           FROM expenses e JOIN funds f ON f.id = e.fund_id JOIN users u ON u.id = e.created_by WHERE e.id = $1",
    )
    .bind(expense_id)
    .fetch_one(&mut *conn)
    .await?)
}

fn title(merchant: &str, amount: i64) -> String {
    if merchant.is_empty() {
        format!("bill {}", fmt_vnd(amount))
    } else {
        format!("bill {merchant} {}", fmt_vnd(amount))
    }
}

/// Người phải xác nhận: người có mặt trong bill trừ người gửi, cộng người đã trả lời (kể cả đã bấm "không dùng").
async fn required(conn: &mut PgConnection, expense_id: Uuid) -> Result<Vec<Uuid>, StoreError> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT p.user_id FROM expense_present p JOIN expenses e ON e.id = p.expense_id
          WHERE p.expense_id = $1 AND p.user_id <> e.created_by
         UNION
         SELECT user_id FROM bill_confirms WHERE expense_id = $1",
    )
    .bind(expense_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Bill vừa gửi: đặt hạn 12 giờ, nhắn riêng từng người cần xác nhận, hẹn hỏi lại (6 giờ) và hết hạn (12 giờ).
pub async fn open_bill_confirm(
    conn: &mut PgConnection,
    expense_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let until = now + Duration::hours(BILL_CONFIRM_HOURS);
    sqlx::query(
        "UPDATE expenses SET needs_confirm = true, confirm_until_sim = $2, confirmed_at_sim = NULL WHERE id = $1",
    )
    .bind(expense_id)
    .bind(until)
    .execute(&mut *conn)
    .await?;
    let (session_id, fund_id, _, merchant, amount, by) = head(conn, expense_id).await?;
    let who = required(conn, expense_id).await?;
    if who.is_empty() {
        return finish(conn, expense_id, now, true).await;
    }
    let text = format!(
        "{by} gửi {}. Bạn kiểm tra giúp: đúng, bạn không dùng, hay bill sai? Quá 12 giờ không bấm thì coi như đồng ý.",
        title(&merchant, amount)
    );
    let card = json!({ "type": "bill_confirm", "expense_id": expense_id });
    for u in who {
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(u),
            text: &text,
            card: Some(card.clone()),
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    let payload = json!({ "expense_id": expense_id });
    schedule_job(
        conn,
        session_id,
        Some(fund_id),
        "bill_confirm_remind",
        now + Duration::hours(REMIND_HOURS),
        payload.clone(),
    )
    .await?;
    schedule_job(conn, session_id, Some(fund_id), "bill_confirm_timeout", until, payload).await?;
    Ok(())
}

/// Trạng thái xác nhận còn mở được trả lời không: bill cần xác nhận, chưa chốt, chưa hủy.
async fn lock_open(conn: &mut PgConnection, expense_id: Uuid) -> Result<(), StoreError> {
    let row: Option<(bool, Option<DateTime<Utc>>, String)> =
        sqlx::query_as("SELECT needs_confirm, confirmed_at_sim, status FROM expenses WHERE id = $1 FOR UPDATE")
            .bind(expense_id)
            .fetch_optional(&mut *conn)
            .await?;
    match row {
        None => Err(StoreError::State("không tìm thấy bill")),
        Some((false, ..)) => Err(StoreError::State("bill này không cần xác nhận")),
        Some((_, Some(_), _)) => Err(StoreError::State("bill đã chốt xác nhận")),
        Some((_, _, s)) if s == "cancelled" => Err(StoreError::State("bill đã hủy")),
        _ => Ok(()),
    }
}

/// Phiếu "bill sai" đang mở hoặc chờ chủ quỹ quyết.
async fn vote_pending(conn: &mut PgConnection, expense_id: Uuid) -> Result<Option<Uuid>, StoreError> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM votes WHERE subject = 'bill' AND subject_id = $1 AND status IN ('open', 'owner_decides')",
    )
    .bind(expense_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(|r| r.0))
}

/// `user` trả lời bill. Trả `true` nếu bill vừa chốt.
pub async fn answer_bill(
    conn: &mut PgConnection,
    expense_id: Uuid,
    user: Uuid,
    answer: BillAnswer<'_>,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    lock_open(conn, expense_id).await?;
    if !required(conn, expense_id).await?.contains(&user) {
        return Err(StoreError::State("bạn không có tên trong bill này"));
    }
    let (key, note) = match &answer {
        BillAnswer::Ok => ("ok", None),
        BillAnswer::NotMine => ("not_mine", None),
        BillAnswer::Wrong(n) => ("wrong", Some(*n)),
    };
    let done: Option<(Uuid,)> = sqlx::query_as(
        "INSERT INTO bill_confirms (expense_id, user_id, answer, note, at_sim) VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT DO NOTHING RETURNING user_id",
    )
    .bind(expense_id)
    .bind(user)
    .bind(key)
    .bind(note)
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    if done.is_none() {
        return Err(StoreError::State("bạn đã trả lời bill này"));
    }
    let (session_id, fund_id, _, merchant, amount, _) = head(conn, expense_id).await?;
    let (name,): (String,) =
        sqlx::query_as("SELECT display_name FROM users WHERE id = $1").bind(user).fetch_one(&mut *conn).await?;
    match answer {
        BillAnswer::Ok => {}
        BillAnswer::NotMine => {
            drop_users(conn, expense_id, &[user]).await?;
            let text = format!(
                "{name} không dùng {}: phần của {name} chia lại cho những người còn lại.",
                title(&merchant, amount)
            );
            group_note(conn, session_id, fund_id, expense_id, &text, now).await?;
        }
        BillAnswer::Wrong(note) => {
            if vote_pending(conn, expense_id).await?.is_none() {
                let options = json!([
                    { "key": "a", "label": "Giữ bill như cũ", "expense_id": expense_id, "choice": "keep" },
                    { "key": "b", "label": "Bỏ phần của người báo sai", "expense_id": expense_id, "choice": "drop" },
                    { "key": "c", "label": "Người gửi tự chịu, không chia nhóm", "expense_id": expense_id, "choice": "creator" },
                ]);
                let question = format!(
                    "{name} báo {} sai: \u{201c}{note}\u{201d}. Nhóm quyết bill này tính thế nào?",
                    title(&merchant, amount)
                );
                let hours = spend_vote_hours(conn, fund_id).await?;
                let v = NewVote {
                    session_id,
                    fund_id,
                    subject: "bill",
                    subject_id: Some(expense_id),
                    proposer: user,
                    question: &question,
                    closes_at_sim: now + Duration::hours(hours),
                    options: Some(options),
                };
                open_vote_with(conn, v, now).await?;
            }
        }
    }
    let (until,): (Option<DateTime<Utc>>,) = sqlx::query_as("SELECT confirm_until_sim FROM expenses WHERE id = $1")
        .bind(expense_id)
        .fetch_one(&mut *conn)
        .await?;
    let timed_out = until.is_some_and(|u| now >= u);
    let before: (Option<DateTime<Utc>>,) = sqlx::query_as("SELECT confirmed_at_sim FROM expenses WHERE id = $1")
        .bind(expense_id)
        .fetch_one(&mut *conn)
        .await?;
    finish(conn, expense_id, now, timed_out).await?;
    let after: (Option<DateTime<Utc>>,) = sqlx::query_as("SELECT confirmed_at_sim FROM expenses WHERE id = $1")
        .bind(expense_id)
        .fetch_one(&mut *conn)
        .await?;
    Ok(before.0.is_none() && after.0.is_some())
}

/// Bỏ `users` khỏi bill: không còn có mặt, bỏ món đã nhận.
async fn drop_users(conn: &mut PgConnection, expense_id: Uuid, users: &[Uuid]) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM expense_present WHERE expense_id = $1 AND user_id = ANY($2)")
        .bind(expense_id)
        .bind(users)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "DELETE FROM item_claims WHERE user_id = ANY($2) AND item_id IN (SELECT id FROM expense_items WHERE expense_id = $1)",
    )
    .bind(expense_id)
    .bind(users)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn group_note(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    expense_id: Uuid,
    text: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let card = json!({ "type": "bill", "expense_id": expense_id });
    post_message(
        conn,
        NewMessage { session_id, fund_id, to_user: None, text, card: Some(card), draft: false, at_sim: now },
    )
    .await?;
    Ok(())
}

/// Chốt bill nếu đủ: không còn phiếu "bill sai" đang chờ, và mọi người đã trả lời (hoặc đã quá 12 giờ).
async fn finish(
    conn: &mut PgConnection,
    expense_id: Uuid,
    now: DateTime<Utc>,
    timed_out: bool,
) -> Result<(), StoreError> {
    if vote_pending(conn, expense_id).await?.is_some() {
        return Ok(());
    }
    if !timed_out {
        let need = required(conn, expense_id).await?;
        let (answered,): (i64,) = sqlx::query_as("SELECT count(*) FROM bill_confirms WHERE expense_id = $1")
            .bind(expense_id)
            .fetch_one(&mut *conn)
            .await?;
        if (answered as usize) < need.len() {
            return Ok(());
        }
    }
    let done: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE expenses SET confirmed_at_sim = $2
          WHERE id = $1 AND needs_confirm AND confirmed_at_sim IS NULL AND status <> 'cancelled' RETURNING id",
    )
    .bind(expense_id)
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    if done.is_none() {
        return Ok(());
    }
    let (session_id, fund_id, _, merchant, amount, _) = head(conn, expense_id).await?;
    let text = if timed_out {
        format!(
            "{} đã chốt (quá 12 giờ, ai chưa bấm coi như đồng ý), giờ tính vào số dư.",
            capital(&title(&merchant, amount))
        )
    } else {
        format!("{} đã được mọi người xác nhận, giờ tính vào số dư.", capital(&title(&merchant, amount)))
    };
    group_note(conn, session_id, fund_id, expense_id, &text, now).await
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// `bill_confirm_remind`: 6 giờ sau khi gửi, hỏi lại riêng người chưa bấm.
pub async fn remind_bill_confirm(
    conn: &mut PgConnection,
    expense_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    if lock_open(conn, expense_id).await.is_err() {
        return Ok(());
    }
    let (session_id, fund_id, _, merchant, amount, by) = head(conn, expense_id).await?;
    let pending: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT p.user_id FROM expense_present p JOIN expenses e ON e.id = p.expense_id
          WHERE p.expense_id = $1 AND p.user_id <> e.created_by
            AND NOT EXISTS (SELECT 1 FROM bill_confirms c WHERE c.expense_id = p.expense_id AND c.user_id = p.user_id)",
    )
    .bind(expense_id)
    .fetch_all(&mut *conn)
    .await?;
    let text = format!(
        "Nhắc lại: bạn chưa xác nhận {} {by} gửi. Còn 6 giờ, quá hạn không bấm thì coi như đồng ý.",
        title(&merchant, amount)
    );
    let card = json!({ "type": "bill_confirm", "expense_id": expense_id });
    for (u,) in pending {
        let m = NewMessage {
            session_id,
            fund_id,
            to_user: Some(u),
            text: &text,
            card: Some(card.clone()),
            draft: false,
            at_sim: now,
        };
        post_message(conn, m).await?;
    }
    Ok(())
}

/// `bill_confirm_timeout`: hết 12 giờ, người chưa bấm coi như đồng ý (còn phiếu "bill sai" thì chờ phiếu đóng).
pub async fn bill_confirm_timeout(
    conn: &mut PgConnection,
    expense_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    if lock_open(conn, expense_id).await.is_err() {
        return Ok(());
    }
    finish(conn, expense_id, now, true).await
}

/// Phiếu "bill sai" ra kết quả (nhóm chọn, hoặc chủ quỹ quyết khi hòa): áp phương án rồi chốt nếu đủ.
pub async fn apply_bill_option(conn: &mut PgConnection, option: &Value, now: DateTime<Utc>) -> Result<(), StoreError> {
    let Some(expense_id) = option.get("expense_id").and_then(Value::as_str).and_then(|s| s.parse::<Uuid>().ok()) else {
        return Ok(());
    };
    let (session_id, fund_id, creator, merchant, amount, by) = head(conn, expense_id).await?;
    let what = title(&merchant, amount);
    let text = match option.get("choice").and_then(Value::as_str) {
        Some("drop") => {
            let rows: Vec<(Uuid,)> =
                sqlx::query_as("SELECT user_id FROM bill_confirms WHERE expense_id = $1 AND answer = 'wrong'")
                    .bind(expense_id)
                    .fetch_all(&mut *conn)
                    .await?;
            let users: Vec<Uuid> = rows.into_iter().map(|r| r.0).collect();
            drop_users(conn, expense_id, &users).await?;
            format!("Nhóm quyết {what}: bỏ phần của người báo sai, chia lại cho người còn lại.")
        }
        Some("creator") => {
            // Chỉ người gửi có mặt, chia đều nguyên số tiền: người gửi chịu hết (ứng tiền túi thì coi như tự trả; quỹ
            // đã chi thì người gửi chịu phần đó trong số dư).
            sqlx::query("DELETE FROM expense_present WHERE expense_id = $1 AND user_id <> $2")
                .bind(expense_id)
                .bind(creator)
                .execute(&mut *conn)
                .await?;
            sqlx::query("INSERT INTO expense_present (expense_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                .bind(expense_id)
                .bind(creator)
                .execute(&mut *conn)
                .await?;
            sqlx::query("UPDATE expenses SET split = 'flat' WHERE id = $1")
                .bind(expense_id)
                .execute(&mut *conn)
                .await?;
            format!("Nhóm quyết {what}: {by} tự chịu, không chia cho nhóm.")
        }
        _ => format!("Nhóm quyết giữ {what} như cũ."),
    };
    group_note(conn, session_id, fund_id, expense_id, &text, now).await?;
    let (until,): (Option<DateTime<Utc>>,) = sqlx::query_as("SELECT confirm_until_sim FROM expenses WHERE id = $1")
        .bind(expense_id)
        .fetch_one(&mut *conn)
        .await?;
    finish(conn, expense_id, now, until.is_some_and(|u| now >= u)).await
}

/// Trạng thái xác nhận cho màn Bill: cần xác nhận không, đã chốt chưa, ai đã trả lời gì, ai còn chờ.
pub async fn bill_confirm_view(conn: &mut PgConnection, expense_id: Uuid, me: Uuid) -> Result<Value, StoreError> {
    let (needs, until, confirmed, status): (bool, Option<DateTime<Utc>>, Option<DateTime<Utc>>, String) =
        sqlx::query_as("SELECT needs_confirm, confirm_until_sim, confirmed_at_sim, status FROM expenses WHERE id = $1")
            .bind(expense_id)
            .fetch_one(&mut *conn)
            .await?;
    if !needs {
        return Ok(Value::Null);
    }
    let need = required(conn, expense_id).await?;
    let answers: Vec<(Uuid, String, String, Option<String>)> = sqlx::query_as(
        "SELECT c.user_id, u.display_name, c.answer, c.note FROM bill_confirms c JOIN users u ON u.id = c.user_id
          WHERE c.expense_id = $1 ORDER BY c.at_sim",
    )
    .bind(expense_id)
    .fetch_all(&mut *conn)
    .await?;
    let waiting: Vec<(String,)> =
        sqlx::query_as("SELECT display_name FROM users WHERE id = ANY($1) ORDER BY display_name")
            .bind(need.iter().filter(|u| !answers.iter().any(|a| a.0 == **u)).copied().collect::<Vec<_>>())
            .fetch_all(&mut *conn)
            .await?;
    let mine = answers.iter().find(|a| a.0 == me).map(|a| a.2.clone());
    let vote = vote_pending(conn, expense_id).await?;
    let open = confirmed.is_none() && status != "cancelled";
    Ok(json!({
        "until_sim": until, "confirmed": confirmed.is_some(), "open": open,
        "required": need.len(), "answered": answers.len(),
        "answers": answers.iter().map(|a| json!({ "name": a.1, "answer": a.2, "note": a.3 })).collect::<Vec<_>>(),
        "waiting": waiting.into_iter().map(|w| w.0).collect::<Vec<_>>(),
        "my_answer": mine, "can_answer": open && mine.is_none() && need.contains(&me),
        "vote_id": vote,
    }))
}
