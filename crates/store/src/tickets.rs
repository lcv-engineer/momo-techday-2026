//! Vé của tôi và khiếu nại hoàn tiền (quyết định 03/12).
//!
//! - Mỗi món đặt được trong kế hoạch, mua xong, xuất vé điện tử riêng cho từng người còn trong quỹ: chung một mã đặt chỗ,
//!   ghế / giường / số vé riêng. Mã, ghế là GIẢ LẬP (không gọi hãng thật).
//! - Sự cố (hủy chuyến, trễ > 3 giờ, điểm đóng cửa) → agent tự gửi khiếu nại tới nhà cung cấp (giả lập), báo nhóm; được
//!   duyệt thì hoàn 100% giá đã trả về quỹ, vé đánh dấu đã hoàn, món bị bỏ khỏi kế hoạch.

use chrono::{DateTime, Duration, NaiveTime, Utc};
use domain::{AccountId, Amount};
use serde_json::{json, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    execute_transfer, fmt_vnd, post_message, schedule::vn_time, schedule_job, trip_remind::trip_times, NewMessage,
    NewTransfer, StoreError,
};

/// Khiếu nại được nhà cung cấp (giả lập) xử lý sau bao lâu.
pub const COMPLAINT_HOURS: i64 = 2;

/// Mã 6 ký tự (chữ hoa + số) suy ra từ một uuid: ổn định, đủ khác nhau cho demo.
fn short_code(id: Uuid) -> String {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    id.as_bytes().iter().take(6).map(|b| A[usize::from(*b) % A.len()] as char).collect()
}

/// Ghế / giường / phòng của người thứ `i` (0-based) trong `n` người, theo loại món.
fn seat(kind: &str, i: usize, n: usize) -> Option<String> {
    match kind {
        "flight" => Some(format!("{}{}", 12 + i / 6, ['A', 'B', 'C', 'D', 'E', 'F'][i % 6])),
        "train" => Some(format!("Toa 3 · giường {}", i + 1)),
        "bus" => Some(format!("Giường {}", i + 1)),
        "stay" => Some("Phòng chung của nhóm".into()),
        "ticket" => Some(format!("Vé {}/{n}", i + 1)),
        _ => None,
    }
}

/// Ngày (giờ) dùng vé: chuyến đi / về theo lịch chuyến; điểm tham quan theo ngày trong lịch trình; chỗ ở ngày nhận phòng.
#[allow(clippy::too_many_arguments)]
fn valid_on(
    kind: &str,
    item_catalog: Uuid,
    direction: Option<&str>,
    depart_min: Option<i32>,
    travel_min: Option<i32>,
    depart: Option<DateTime<Utc>>,
    days: i32,
    plan: Option<&Value>,
) -> Option<DateTime<Utc>> {
    let depart = depart?;
    let day = vn_time(depart).date_naive();
    if let (Some(dir), Some(dep)) = (direction, depart_min) {
        let kind = if kind == "ticket" { "bus" } else { kind };
        return Some(trip_times(day, dir, dep.into(), travel_min.unwrap_or(0).into(), days.into(), kind).0);
    }
    let midnight = day.and_time(NaiveTime::MIN).and_utc() - Duration::hours(7);
    let index = plan
        .and_then(Value::as_array)
        .and_then(|d| {
            d.iter().position(|day| {
                day["stops"].as_array().is_some_and(|s| s.iter().any(|x| x["catalog_id"] == json!(item_catalog)))
            })
        })
        .unwrap_or(0);
    Some(midnight + Duration::days(index as i64) + Duration::hours(8))
}

/// Xuất vé cho từng người còn trong quỹ khi một món vừa mua. Món ngoài danh mục (không đặt được) thì không có vé.
pub async fn issue_tickets(
    conn: &mut PgConnection,
    fund_id: Uuid,
    item_id: Uuid,
    now: DateTime<Utc>,
) -> Result<usize, StoreError> {
    type Row =
        (String, Uuid, String, Option<String>, Option<i32>, Option<i32>, Option<DateTime<Utc>>, i32, Option<Value>);
    let row: Option<Row> = sqlx::query_as(
        "SELECT c.kind, c.id, i.name, c.direction, c.depart_min, c.travel_min, t.depart_sim, t.days, t.plan
           FROM plan_items i JOIN service_catalog c ON c.id = i.catalog_id JOIN trips t ON t.fund_id = i.fund_id
          WHERE i.id = $1 AND i.fund_id = $2",
    )
    .bind(item_id)
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((kind, catalog, name, direction, dep, travel, depart, days, plan)) = row else { return Ok(0) };
    let members: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT m.user_id FROM fund_members m JOIN users u ON u.id = m.user_id
          WHERE m.fund_id = $1 AND m.left_at IS NULL ORDER BY u.display_name",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let when = valid_on(&kind, catalog, direction.as_deref(), dep, travel, depart, days, plan.as_ref());
    let code = short_code(item_id);
    for (i, (user,)) in members.iter().enumerate() {
        sqlx::query(
            "INSERT INTO tickets (id, fund_id, plan_item_id, user_id, kind, title, booking_code, seat, valid_on, created_at_sim)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(item_id)
        .bind(user)
        .bind(&kind)
        .bind(&name)
        .bind(&code)
        .bind(seat(&kind, i, members.len()))
        .bind(when)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    }
    Ok(members.len())
}

/// Nhà cung cấp hiển thị trong khiếu nại: phần trước dấu "·" của tên chuyến (vd "Vietjet Air"), không thì tên món.
fn provider_of(name: &str) -> String {
    let name = name.trim_start_matches("Đi: ").trim_start_matches("Về: ");
    // Bỏ giờ chạy ở cuối tên chuyến ("… 06:15 → 07:05").
    let name = name.split(" → ").next().unwrap_or(name);
    let name = match name.rsplit_once(' ') {
        Some((head, tail)) if tail.len() == 5 && tail.as_bytes()[2] == b':' => head,
        _ => name,
    };
    match name.split(" · ").nth(1) {
        Some(p) if name.starts_with("Tàu") => p.trim().into(),
        _ => name.split(" · ").next().unwrap_or(name).trim().into(),
    }
}

fn incident_label(incident: &str) -> &'static str {
    match incident {
        "cancelled" => "bị hủy",
        "delayed" => "trễ hơn 3 giờ",
        _ => "đóng cửa ngày đi",
    }
}

/// Sự cố với một món đã mua (giả lập từ Bảng điều khiển demo): agent tự gửi khiếu nại hoàn 100% giá đã trả, báo nhóm,
/// hẹn nhà cung cấp trả lời sau [`COMPLAINT_HOURS`] giờ. Trả mã khiếu nại.
pub async fn file_complaint(
    conn: &mut PgConnection,
    item_id: Uuid,
    incident: &str,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let row: Option<(Uuid, Uuid, String, String, i64, String)> = sqlx::query_as(
        "SELECT f.id, f.session_id, i.name, i.status, COALESCE(e.amount, i.est_amount), f.status
           FROM plan_items i JOIN funds f ON f.id = i.fund_id LEFT JOIN expenses e ON e.id = i.expense_id
          WHERE i.id = $1 FOR UPDATE OF i",
    )
    .bind(item_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (fund_id, session_id, name, status, amount, fund_status) =
        row.ok_or(StoreError::State("không tìm thấy món"))?;
    if status != "purchased" {
        return Err(StoreError::State("chỉ khiếu nại món đã mua"));
    }
    if fund_status == "closed" || fund_status == "cancelled" {
        return Err(StoreError::State("quỹ đã đóng"));
    }
    let id = Uuid::new_v4();
    let code = format!("KN-{}", short_code(id));
    let inserted = sqlx::query(
        "INSERT INTO complaints (id, fund_id, plan_item_id, incident, code, amount, created_at_sim)
         VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (plan_item_id) DO NOTHING",
    )
    .bind(id)
    .bind(fund_id)
    .bind(item_id)
    .bind(incident)
    .bind(&code)
    .bind(amount)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(StoreError::State("món này đã có khiếu nại"));
    }
    let provider = provider_of(&name);
    let text = format!(
        "Sự cố: {name} {}. Mình đã tự gửi khiếu nại tới {provider} (mã {code}), đề nghị hoàn {} về quỹ; dự kiến có kết quả trong {COMPLAINT_HOURS} giờ.",
        incident_label(incident),
        fmt_vnd(amount)
    );
    let card =
        json!({ "type": "complaint", "code": code, "status": "filed", "plan_item_id": item_id, "amount": amount });
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now };
    post_message(conn, m).await?;
    let at = now + Duration::hours(COMPLAINT_HOURS);
    schedule_job(conn, session_id, Some(fund_id), "complaint_resolve", at, json!({ "complaint_id": id })).await?;
    Ok(code)
}

/// Nhà cung cấp (giả lập) chấp nhận khiếu nại: hoàn tiền về quỹ, hủy vé của mọi người, bỏ món khỏi kế hoạch, báo nhóm.
pub async fn resolve_complaint(
    conn: &mut PgConnection,
    complaint_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    type Row = (Uuid, Uuid, Uuid, Uuid, String, i64, String, String);
    let row: Option<Row> = sqlx::query_as(
        "SELECT c.fund_id, f.session_id, f.account_id, c.plan_item_id, c.code, c.amount, c.status, i.name
           FROM complaints c JOIN funds f ON f.id = c.fund_id JOIN plan_items i ON i.id = c.plan_item_id
          WHERE c.id = $1 FOR UPDATE OF c",
    )
    .bind(complaint_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((fund_id, session_id, account, item_id, code, amount, status, name)) = row else { return Ok(()) };
    if status != "filed" {
        return Ok(());
    }
    let (provider,): (Uuid,) =
        sqlx::query_as("SELECT id FROM accounts WHERE session_id = $1 AND type = 'system' LIMIT 1")
            .bind(session_id)
            .fetch_one(&mut *conn)
            .await?;
    if amount > 0 {
        let memo = format!("Hoàn tiền khiếu nại {code}");
        execute_transfer(
            conn,
            NewTransfer {
                session_id,
                from: AccountId(provider),
                to: AccountId(account),
                amount: Amount::new(amount)?,
                memo: &memo,
                kind: "transfer",
                idempotency_key: &format!("{session_id}:refund:{complaint_id}"),
                at_sim: now,
                skip_funds_check: true,
            },
        )
        .await?;
    }
    sqlx::query("UPDATE complaints SET status = 'refunded', resolved_at_sim = $2 WHERE id = $1")
        .bind(complaint_id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE tickets SET status = 'refunded' WHERE plan_item_id = $1")
        .bind(item_id)
        .execute(&mut *conn)
        .await?;
    // Khoản chi mua món này đã được hoàn: không còn là tiền đã tiêu (tất toán khớp tiền quỹ).
    sqlx::query(
        "UPDATE expenses SET status = 'refunded'
          WHERE id = (SELECT expense_id FROM plan_items WHERE id = $1) AND status = 'paid'",
    )
    .bind(item_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE plan_items SET status = 'cancelled' WHERE id = $1").bind(item_id).execute(&mut *conn).await?;
    let provider = provider_of(&name);
    let text = format!(
        "{provider} đã chấp nhận khiếu nại {code}: hoàn {} về quỹ. Vé {name} của mọi người đã hủy. Chủ quỹ nhắn agent nếu muốn đặt lại chỗ khác nhé.",
        fmt_vnd(amount)
    );
    let card =
        json!({ "type": "complaint", "code": code, "status": "refunded", "plan_item_id": item_id, "amount": amount });
    let m = NewMessage { session_id, fund_id, to_user: None, text: &text, card: Some(card), draft: false, at_sim: now };
    post_message(conn, m).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats_and_providers() {
        assert_eq!(seat("flight", 0, 4).as_deref(), Some("12A"));
        assert_eq!(seat("flight", 7, 8).as_deref(), Some("13B"));
        assert_eq!(seat("ticket", 1, 4).as_deref(), Some("Vé 2/4"));
        assert_eq!(provider_of("Đi: Vietjet Air · máy bay 06:15 → 07:05"), "Vietjet Air");
        assert_eq!(provider_of("Về: Tàu SE8 · Đường sắt Việt Nam 06:00 → 13:43"), "Đường sắt Việt Nam");
        assert_eq!(provider_of("Bà Nà Hills (cáp treo khứ hồi)"), "Bà Nà Hills (cáp treo khứ hồi)");
        assert_eq!(short_code(Uuid::nil()), "AAAAAA");
    }
}
