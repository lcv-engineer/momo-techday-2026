//! Tiền sang chuyến sau (quyết định 30/11).
//!
//! - Người có số dư dương tự chọn "Giữ cho chuyến sau" thay vì hoàn về ví (mặc định hoàn).
//! - Người còn thiếu chọn "Trừ vào chuyến sau" chỉ khi tổng tiền người khác giữ lại đủ bù:
//!   phần thiếu lấy từ tiền giữ lại; ở quỹ chuyến sau, kỳ góp 1 của họ cộng thêm đúng số đó.
//! - "Chuyến sau đi đâu?": quỹ mới nhận phần giữ lại; kỳ góp 1 ghi phần đó là tiền đã góp của từng người.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{execute_transfer, fmt_vnd, post_message, settlement_table, NewMessage, NewTransfer, StoreError};
use domain::{AccountId, Amount};

/// Tổng tiền người khác (khác `except`) đang chọn giữ, và tổng phần người khác đang chọn trừ.
async fn totals(conn: &mut PgConnection, fund_id: Uuid, except: Uuid) -> Result<(i64, i64), StoreError> {
    let t = settlement_table(conn, fund_id).await?;
    let choices: Vec<(Uuid, String)> = sqlx::query_as("SELECT user_id, kind FROM carry_choices WHERE fund_id = $1")
        .bind(fund_id)
        .fetch_all(&mut *conn)
        .await?;
    let bal = |u: Uuid| t.rows.iter().find(|r| r.user_id == u).map_or(0, |r| r.balance);
    let keep = choices.iter().filter(|c| c.1 == "keep" && c.0 != except).map(|c| bal(c.0).max(0)).sum();
    let defer = choices.iter().filter(|c| c.1 == "defer" && c.0 != except).map(|c| (-bal(c.0)).max(0)).sum();
    Ok((keep, defer))
}

/// Chọn cho phần của mình khi bảng số dư đang chờ xác nhận: `keep`, `defer` hoặc `None` (hoàn / góp ngay như thường).
pub async fn set_carry_choice(
    conn: &mut PgConnection,
    fund_id: Uuid,
    user: Uuid,
    kind: Option<&str>,
) -> Result<(), StoreError> {
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM funds WHERE id = $1 FOR UPDATE").bind(fund_id).fetch_one(&mut *conn).await?;
    if status != "confirming" {
        return Err(StoreError::State("chỉ chọn được khi bảng số dư đang chờ xác nhận"));
    }
    let t = settlement_table(conn, fund_id).await?;
    let mine = t.rows.iter().find(|r| r.user_id == user).map_or(0, |r| r.balance);
    match kind {
        None => {}
        Some("keep") if mine <= 0 => return Err(StoreError::State("bạn không có tiền dư để giữ")),
        Some("defer") if mine >= 0 => return Err(StoreError::State("bạn không còn thiếu")),
        Some("defer") => {
            let (keep, defer) = totals(conn, fund_id, user).await?;
            if keep < defer - mine {
                return Err(StoreError::State("tiền người khác giữ cho chuyến sau chưa đủ bù, bạn góp phần thiếu nhé"));
            }
        }
        Some("keep") => {
            // Bỏ giữ của người khác không được làm hụt phần đã cho trừ; ở đây chỉ thêm giữ nên luôn an toàn.
        }
        Some(_) => return Err(StoreError::State("lựa chọn không hợp lệ")),
    }
    if kind.is_none() {
        // Bỏ "giữ" thì phần giữ còn lại vẫn phải đủ bù những người đã chọn trừ.
        let (keep, defer) = totals(conn, fund_id, user).await?;
        if keep < defer {
            return Err(StoreError::State(
                "đã có người trừ vào chuyến sau dựa trên phần bạn giữ; đổi lại cần chủ quỹ gửi lại bảng",
            ));
        }
        sqlx::query("DELETE FROM carry_choices WHERE fund_id = $1 AND user_id = $2")
            .bind(fund_id)
            .bind(user)
            .execute(&mut *conn)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO carry_choices (fund_id, user_id, kind) VALUES ($1,$2,$3)
             ON CONFLICT (fund_id, user_id) DO UPDATE SET kind = EXCLUDED.kind, amount = NULL",
        )
        .bind(fund_id)
        .bind(user)
        .bind(kind)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Quỹ chuyến sau `new_fund` (vừa tạo, cùng nhóm) nhận phần giữ lại của quỹ đã tất toán `old_fund`.
/// Trả về số tiền đã chuyển.
pub async fn carry_into(
    conn: &mut PgConnection,
    old_fund: Uuid,
    new_fund: Uuid,
    by: Uuid,
    now: DateTime<Utc>,
) -> Result<i64, StoreError> {
    let row: Option<(Uuid, Uuid, Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT session_id, owner_id, account_id, status, carried_to FROM funds WHERE id = $1 FOR UPDATE",
    )
    .bind(old_fund)
    .fetch_optional(&mut *conn)
    .await?;
    let (session_id, owner, account, status, carried) = row.ok_or(StoreError::State("không tìm thấy chuyến trước"))?;
    if owner != by || status != "closed" || carried.is_some() {
        return Err(StoreError::State("chuyến trước chưa tất toán, đã chuyển rồi, hoặc bạn không phải chủ quỹ"));
    }
    let choices: Vec<(Uuid, String, i64)> =
        sqlx::query_as("SELECT user_id, kind, amount FROM carry_choices WHERE fund_id = $1 AND amount IS NOT NULL")
            .bind(old_fund)
            .fetch_all(&mut *conn)
            .await?;
    let (new_account,): (Uuid,) =
        sqlx::query_as("SELECT account_id FROM funds WHERE id = $1").bind(new_fund).fetch_one(&mut *conn).await?;
    let amount = crate::balance(conn, AccountId(account)).await?;
    if amount > 0 {
        execute_transfer(
            conn,
            NewTransfer {
                session_id,
                from: AccountId(account),
                to: AccountId(new_account),
                amount: Amount::new(amount)?,
                memo: "tiền giữ từ chuyến trước",
                kind: "transfer",
                idempotency_key: &format!("{session_id}:carry:{old_fund}"),
                at_sim: now,
                skip_funds_check: false,
            },
        )
        .await?;
    }
    for (user, kind, amount) in &choices {
        let signed = if kind == "keep" { *amount } else { -amount };
        sqlx::query("UPDATE fund_members SET carry = carry + $3 WHERE fund_id = $1 AND user_id = $2")
            .bind(new_fund)
            .bind(user)
            .bind(signed)
            .execute(&mut *conn)
            .await?;
    }
    sqlx::query("UPDATE funds SET carried_to = $2 WHERE id = $1")
        .bind(old_fund)
        .bind(new_fund)
        .execute(&mut *conn)
        .await?;
    let text = format!(
        "Chuyến sau đã nhận {} tiền giữ lại từ chuyến trước; ghi vào kỳ góp đầu của từng người.",
        fmt_vnd(amount)
    );
    let m =
        NewMessage { session_id, fund_id: new_fund, to_user: None, text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(amount)
}
