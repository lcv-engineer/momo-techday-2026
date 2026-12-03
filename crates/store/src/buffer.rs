//! Biểu quyết mức dự phòng của kế hoạch chuyến đi (quyết định 02/12, BL §7.4).
//!
//! Mở cùng lúc với phiếu kế hoạch: 5% / 10% / 20% và một mức chủ quỹ tự điền (0–30%). Kế hoạch tạm tính 10%.
//! Mức thắng → tính lại dòng "Dự phòng", tổng và mức góp. Quỹ chỉ lập (thẻ xác nhận cho chủ quỹ) khi phiếu kế
//! hoạch đã thông qua **và** phiếu dự phòng đã xong, phiếu nào xong sau thì phiếu đó gửi thẻ.

use chrono::{DateTime, Utc};
use domain::plan;
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    messages::{post_message, NewMessage},
    proposals::owner_proposal,
    schedule::{collect_dates, fmt_vnd, pay_dates, pay_phrase},
    votes::{open_vote_with, NewVote},
    StoreError,
};

/// Các mức có sẵn trên phiếu (khóa phương án a, b, c); mức tự điền là d.
pub const BUFFER_CHOICES: [(&str, u32); 3] = [("a", 5), ("b", 10), ("c", 20)];
/// Mức tự điền tối đa: giữ mức góp không bị đẩy quá cao.
pub const BUFFER_MAX_PCT: u32 = 30;

/// Một phương án trên phiếu: nhãn ghi luôn mức góp mỗi người để nhóm so sánh.
pub fn buffer_option(key: &str, pct: u32, subtotal: i64, people: u32, months: u32) -> Value {
    let total = plan::estimate(&[subtotal], pct);
    let monthly = plan::monthly_amount(total, people, months).unwrap_or(0);
    json!({ "key": key, "pct": pct,
            "label": format!("Dự phòng {pct}%: dự toán {}, mỗi người {}", fmt_vnd(total), pay_phrase(monthly, months)) })
}

/// Mở phiếu dự phòng cho kế hoạch vừa lập (`subtotal`: dự toán chưa cộng dự phòng).
#[allow(clippy::too_many_arguments)]
pub async fn open_buffer_vote(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    proposer: Uuid,
    subtotal: i64,
    people: u32,
    months: u32,
    closes_at_sim: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<Uuid, StoreError> {
    let options: Vec<Value> =
        BUFFER_CHOICES.iter().map(|(k, p)| buffer_option(k, *p, subtotal, people, months)).collect();
    let question =
        format!("Quỹ nên dự trù thêm bao nhiêu so với dự toán {}? Cả nhóm chọn mức dự phòng:", fmt_vnd(subtotal));
    let v = NewVote {
        session_id,
        fund_id,
        subject: "buffer",
        subject_id: Some(fund_id),
        proposer,
        question: &question,
        closes_at_sim,
        options: Some(Value::Array(options)),
    };
    open_vote_with(conn, v, now).await
}

/// Kế hoạch vừa được sửa (thêm/bỏ hạng mục): phiếu dự phòng còn mở thì tính lại dự toán và mức góp trên từng mức
/// (giữ nguyên khóa và %, kể cả mức tự điền), cập nhật thẻ trong chat và xóa phiếu đã bầu để mọi người chọn lại.
pub async fn refresh_buffer_vote(conn: &mut PgConnection, fund_id: Uuid) -> Result<(), StoreError> {
    let row: Option<(Uuid, Option<Value>)> =
        sqlx::query_as("SELECT id, options FROM votes WHERE fund_id = $1 AND subject = 'buffer' AND status = 'open'")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((vote_id, Some(Value::Array(old)))) = row else { return Ok(()) };
    let (subtotal, people, months) = buffer_basis(conn, fund_id).await?;
    let options: Vec<Value> = old
        .iter()
        .filter_map(|o| {
            let key = o.get("key")?.as_str()?;
            let pct = o.get("pct")?.as_u64()? as u32;
            Some(buffer_option(key, pct, subtotal, people, months))
        })
        .collect();
    let options = Value::Array(options);
    sqlx::query("UPDATE votes SET options = $2 WHERE id = $1").bind(vote_id).bind(&options).execute(&mut *conn).await?;
    sqlx::query("UPDATE messages SET card = jsonb_set(card, '{options}', $2) WHERE card->>'vote_id' = $1::text")
        .bind(vote_id)
        .bind(&options)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM ballots WHERE vote_id = $1").bind(vote_id).execute(&mut *conn).await?;
    Ok(())
}

/// Dữ liệu để tính lại: dự toán chưa dự phòng, số người, số kỳ góp (như lúc lên kèo: từ ngày tạo quỹ tới hạn chốt).
pub async fn buffer_basis(conn: &mut PgConnection, fund_id: Uuid) -> Result<(i64, u32, u32), StoreError> {
    let (subtotal, people, created, lock): (i64, i32, DateTime<Utc>, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT COALESCE((SELECT SUM(est_amount) FROM plan_items
                           WHERE fund_id = f.id AND category <> 'buffer' AND status <> 'cancelled'), 0)::bigint,
                t.people, f.created_at_sim, f.deadline_sim
           FROM funds f JOIN trips t ON t.fund_id = f.id WHERE f.id = $1",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let months = lock.map_or(0, |l| pay_dates(created, l).len()) as u32;
    Ok((subtotal, people.max(0) as u32, months.max(1)))
}

/// Áp mức dự phòng đã chọn: dòng "Dự phòng", tổng, mức góp; rồi gửi thẻ lập quỹ nếu phiếu kế hoạch đã qua.
/// Quỹ đã lập (không còn nháp) thì không đổi gì.
pub async fn apply_buffer(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    option: &Value,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let pct = option.get("pct").and_then(Value::as_u64).unwrap_or(10).min(u64::from(BUFFER_MAX_PCT)) as u32;
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM funds WHERE id = $1 FOR UPDATE").bind(fund_id).fetch_one(&mut *conn).await?;
    if status != "draft" {
        return Ok(());
    }
    let (total, monthly, months) = recompute(conn, fund_id, pct).await?;
    let text = format!("Mức dự phòng {pct}%: dự toán {}, mỗi người {}.", fmt_vnd(total), pay_phrase(monthly, months));
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    propose_trip_fund_if_ready(conn, session_id, fund_id, now).await
}

/// Tính lại dòng "Dự phòng {pct}%", trips.buffer_pct và mức góp từ các hạng mục hiện có. Trả (tổng, mức góp, số kỳ).
async fn recompute(conn: &mut PgConnection, fund_id: Uuid, pct: u32) -> Result<(i64, i64, u32), StoreError> {
    let (subtotal, people, months) = buffer_basis(conn, fund_id).await?;
    let total = plan::estimate(&[subtotal], pct);
    let monthly = plan::monthly_amount(total, people, months).unwrap_or(0);
    sqlx::query("DELETE FROM plan_items WHERE fund_id = $1 AND category = 'buffer' AND status = 'planned'")
        .bind(fund_id)
        .execute(&mut *conn)
        .await?;
    if total > subtotal {
        sqlx::query("INSERT INTO plan_items (id, fund_id, category, name, est_amount) VALUES ($1,$2,'buffer',$3,$4)")
            .bind(Uuid::new_v4())
            .bind(fund_id)
            .bind(format!("Dự phòng {pct}%"))
            .bind(total - subtotal)
            .execute(&mut *conn)
            .await?;
    }
    sqlx::query("UPDATE trips SET buffer_pct = $2, monthly_amount = $3 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(pct as i32)
        .bind(monthly)
        .execute(&mut *conn)
        .await?;
    Ok((total, monthly, months))
}

/// Áp gói nhóm đã chọn (quyết định 02/12): thay hạng mục và lịch trình bằng của gói (dữ liệu nằm sẵn trong phương án),
/// giữ mức dự phòng hiện tại, tính lại mức góp; rồi gửi thẻ lập quỹ nếu phiếu dự phòng cũng xong.
pub async fn apply_package(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    option: &Value,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let (status, pct): (String, i32) = sqlx::query_as(
        "SELECT f.status, t.buffer_pct FROM funds f JOIN trips t ON t.fund_id = f.id WHERE f.id = $1 FOR UPDATE OF f",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    if status != "draft" {
        return Ok(());
    }
    sqlx::query("DELETE FROM plan_items WHERE fund_id = $1 AND category <> 'buffer' AND status = 'planned'")
        .bind(fund_id)
        .execute(&mut *conn)
        .await?;
    for l in option.get("lines").and_then(Value::as_array).into_iter().flatten() {
        let catalog_id = l.get("catalog_id").and_then(Value::as_str).and_then(|s| s.parse::<Uuid>().ok());
        sqlx::query(
            "INSERT INTO plan_items (id, fund_id, category, name, est_amount, catalog_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(l.get("category").and_then(Value::as_str).unwrap_or("activity"))
        .bind(l.get("name").and_then(Value::as_str).unwrap_or_default())
        .bind(l.get("amount").and_then(Value::as_i64).unwrap_or(0))
        .bind(catalog_id)
        .execute(&mut *conn)
        .await?;
    }
    sqlx::query("UPDATE trips SET plan = $2 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(option.get("plan_days").cloned().unwrap_or(Value::Null))
        .execute(&mut *conn)
        .await?;
    let (total, monthly, months) = recompute(conn, fund_id, pct.max(0) as u32).await?;
    let name = option.get("name").and_then(Value::as_str).unwrap_or_default();
    let text = format!(
        "Nhóm chọn gói {name}: dự toán {} (gồm dự phòng {pct}%), mỗi người {}.",
        fmt_vnd(total),
        pay_phrase(monthly, months)
    );
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await?;
    propose_trip_fund_if_ready(conn, session_id, fund_id, now).await
}

/// Thẻ "lập quỹ" cho chủ quỹ khi kế hoạch đã được duyệt (phiếu kế hoạch qua, hoặc phiếu chọn gói đã có gói) và
/// không còn phiếu dự phòng / chọn gói đang mở; gửi một lần.
pub async fn propose_trip_fund_if_ready(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let (plan_ok, buffer_open, already, owner): (bool, bool, bool, Uuid) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM votes WHERE fund_id = $1 AND ((subject = 'plan' AND status IN ('passed', 'owner_decides'))
                                                           OR (subject = 'package' AND status = 'passed'))),
                EXISTS (SELECT 1 FROM votes WHERE fund_id = $1 AND subject IN ('buffer', 'package')
                                              AND status IN ('open', 'owner_decides')),
                EXISTS (SELECT 1 FROM proposals WHERE fund_id = $1 AND intent = 'create_trip_fund'
                                                  AND status IN ('pending', 'confirmed')),
                (SELECT owner_id FROM funds WHERE id = $1)",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    if !plan_ok || already {
        return Ok(());
    }
    if buffer_open {
        let text = "Kế hoạch đã được duyệt. Chờ nhóm chọn xong các phiếu còn lại rồi lập quỹ.";
        let m = NewMessage { session_id, fund_id, to_user: None, text, card: None, draft: false, at_sim: now };
        return post_message(conn, m).await.map(|_| ());
    }
    let text = "Kế hoạch đã chốt. Bấm xác nhận để lập quỹ và mở kỳ góp đầu tiên.";
    owner_proposal(conn, session_id, fund_id, owner, "create_trip_fund", json!({ "fund_id": fund_id }), text, now)
        .await?;
    Ok(())
}

/// Phiếu đổi kế hoạch (`plan_change`, quyết định 02/12) thông qua: bỏ / thêm đúng các dòng đã tính lúc mở phiếu, thay
/// lịch trình nếu có, tính lại dự phòng (giữ mức %) và mức góp. Phiếu kế hoạch còn mở thì xóa phiếu cũ, gia hạn 24 giờ
/// để cả nhóm vote lại. Quỹ đã lập, hoặc hạng mục cần bỏ đã đổi / đã mua → không áp, báo trong chat.
pub async fn apply_plan_change(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    change_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    type Row = (String, Vec<Uuid>, Value, Option<Value>, String, i32);
    let row: Option<Row> = sqlx::query_as(
        "SELECT c.summary, c.remove_ids, c.add_lines, c.plan_days, f.status, t.buffer_pct
           FROM plan_changes c JOIN funds f ON f.id = c.fund_id JOIN trips t ON t.fund_id = c.fund_id
          WHERE c.id = $1 AND c.fund_id = $2 AND c.status = 'voting' FOR UPDATE OF c, f",
    )
    .bind(change_id)
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((summary, remove, add, plan_days, status, pct)) = row else { return Ok(()) };
    let (still,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM plan_items WHERE fund_id = $1 AND id = ANY($2) AND status = 'planned'")
            .bind(fund_id)
            .bind(&remove)
            .fetch_one(&mut *conn)
            .await?;
    // Quỹ đang góp vẫn đổi được (03/12): tính lại mức góp các kỳ còn lại bên dưới.
    if !(status == "draft" || status == "collecting") || still != remove.len() as i64 {
        sqlx::query("UPDATE plan_changes SET status = 'stale' WHERE id = $1")
            .bind(change_id)
            .execute(&mut *conn)
            .await?;
        let text = "Phiếu đổi kế hoạch đã thông qua nhưng kế hoạch đã khác lúc mở phiếu (đã lập quỹ hoặc đã mua), \
                    mình chưa áp. Nhắn lại agent để đổi theo kế hoạch hiện tại nhé.";
        let m = NewMessage { session_id, fund_id, to_user: None, text, card: None, draft: false, at_sim: now };
        return post_message(conn, m).await.map(|_| ());
    }
    sqlx::query("DELETE FROM plan_items WHERE fund_id = $1 AND id = ANY($2)")
        .bind(fund_id)
        .bind(&remove)
        .execute(&mut *conn)
        .await?;
    for l in add.as_array().into_iter().flatten() {
        sqlx::query(
            "INSERT INTO plan_items (id, fund_id, category, name, est_amount, catalog_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(l["category"].as_str().unwrap_or("activity"))
        .bind(l["name"].as_str().unwrap_or_default())
        .bind(l["amount"].as_i64().unwrap_or(0))
        .bind(l["catalog_id"].as_str().and_then(|s| s.parse::<Uuid>().ok()))
        .execute(&mut *conn)
        .await?;
    }
    if let Some(days) = plan_days {
        sqlx::query("UPDATE trips SET plan = $2 WHERE fund_id = $1")
            .bind(fund_id)
            .bind(days)
            .execute(&mut *conn)
            .await?;
    }
    let (total, mut monthly, mut months) = recompute(conn, fund_id, pct.max(0) as u32).await?;
    if status == "collecting" {
        // Quỹ đã có kỳ góp: kỳ đã mở giữ số cũ; các kỳ còn lại góp theo dự toán mới.
        let (m, left) = remaining_monthly(conn, fund_id, total, now).await?;
        apply_monthly(conn, fund_id, m).await?;
        (monthly, months) = (m, left);
    }
    sqlx::query("UPDATE plan_changes SET status = 'applied' WHERE id = $1").bind(change_id).execute(&mut *conn).await?;

    // Phiếu kế hoạch còn mở: kế hoạch đã khác cái mọi người bầu → xóa phiếu, gia hạn và hẹn đóng lại.
    let plan_vote: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM votes WHERE fund_id = $1 AND subject = 'plan' AND status = 'open'")
            .bind(fund_id)
            .fetch_optional(&mut *conn)
            .await?;
    let again = if let Some((vote_id,)) = plan_vote {
        let closes = now + chrono::Duration::hours(24);
        sqlx::query("DELETE FROM ballots WHERE vote_id = $1").bind(vote_id).execute(&mut *conn).await?;
        sqlx::query("UPDATE votes SET closes_at_sim = $2 WHERE id = $1")
            .bind(vote_id)
            .bind(closes)
            .execute(&mut *conn)
            .await?;
        crate::schedule_job(conn, session_id, Some(fund_id), "vote_close", closes, json!({ "vote_id": vote_id }))
            .await?;
        " Kế hoạch đã đổi nên phiếu kế hoạch cũ đã xóa, cả nhóm vote lại nhé!"
    } else {
        ""
    };
    refresh_buffer_vote(conn, fund_id).await?;
    let text = format!(
        "Đã đổi kế hoạch: {summary} Dự toán mới {}, mỗi người {}.{again}",
        fmt_vnd(total),
        pay_phrase(monthly, months)
    );
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: None, draft: false, at_sim: now };
    post_message(conn, m).await.map(|_| ())
}

/// Phiếu đổi kế hoạch không qua: đánh dấu để không áp nhầm về sau.
pub async fn reject_plan_change(conn: &mut PgConnection, change_id: Uuid) -> Result<(), StoreError> {
    sqlx::query("UPDATE plan_changes SET status = 'rejected' WHERE id = $1 AND status = 'voting'")
        .bind(change_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Mức góp cho các kỳ còn lại khi quỹ đang góp mà dự toán đổi thành `total` (03/12): mỗi người cần
/// ⌈total ÷ người⌉, trừ phần các kỳ đã mở (mức cũ × số kỳ), chia đều cho số kỳ còn lại, làm tròn lên 10.000đ
/// (có thể giảm khi điểm mới rẻ hơn, không âm). Không còn kỳ nào: giữ mức cũ, chênh lệch xử lý lúc tất toán.
/// Trả (mức góp, số kỳ còn lại).
pub async fn remaining_monthly(
    conn: &mut PgConnection,
    fund_id: Uuid,
    total: i64,
    now: DateTime<Utc>,
) -> Result<(i64, u32), StoreError> {
    let (monthly, people, lock): (Option<i64>, i64, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT t.monthly_amount,
                (SELECT COUNT(*) FROM fund_members m WHERE m.fund_id = t.fund_id AND m.left_at IS NULL),
                f.deadline_sim
           FROM trips t JOIN funds f ON f.id = t.fund_id WHERE t.fund_id = $1",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let monthly = monthly.unwrap_or(0);
    let (opened, last_due): (i64, Option<DateTime<Utc>>) =
        sqlx::query_as("SELECT COUNT(*), MAX(due_at_sim) FROM periods WHERE fund_id = $1 AND NOT shortfall")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    let left = lock
        .map(|l| collect_dates(now, l).into_iter().filter(|d| last_due.is_none_or(|x| *d > x)).count())
        .unwrap_or(0) as u32;
    if left == 0 || people == 0 {
        return Ok((monthly, 0));
    }
    let per_person = (total + people - 1) / people;
    let rest = (per_person - monthly * opened).max(0);
    let each = (rest + i64::from(left) - 1) / i64::from(left);
    Ok(((each + 9_999) / 10_000 * 10_000, left))
}

/// Ghi mức góp mới cho các kỳ chưa mở: trips, giao kèo và việc `period_open` đang chờ (như `apply_rebalance`).
async fn apply_monthly(conn: &mut PgConnection, fund_id: Uuid, monthly: i64) -> Result<(), StoreError> {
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
    Ok(())
}
