//! Nhắc giờ đi (quyết định 03/12): mỗi vé đi lại đã chọn (chiều đi, chiều về) có 2 tin vào nhóm: 20:00 tối hôm trước
//! và 30 phút trước giờ phải có mặt (máy bay có mặt trước 2 giờ, xe / tàu 1 giờ). Tin thứ hai gửi cả trong giờ yên
//! lặng vì trễ là mất vé. Hẹn lúc quỹ chuyển sang tích lũy (vé đã chốt); tới giờ mà vé đã bị hủy thì bỏ.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{jobs::schedule_job, schedule::vn_time, StoreError};

/// Có mặt ở sân bay / bến / ga trước giờ chạy bao lâu (phút), như dòng "Ra sân bay" trong lịch trình.
pub fn lead_min(kind: &str) -> i64 {
    if kind == "flight" {
        120
    } else {
        60
    }
}

fn place(kind: &str) -> &'static str {
    match kind {
        "flight" => "sân bay",
        "train" => "ga",
        _ => "bến xe",
    }
}

fn hhmm(t: DateTime<Utc>) -> String {
    vn_time(t).format("%H:%M").to_string()
}

/// Mốc giờ của một chuyến: (giờ chạy, giờ có mặt, tin tối hôm trước, tin trước giờ có mặt). `depart_date` là ngày đi
/// của chuyến theo giờ Việt Nam; chuyến chiều đi chạy qua đêm (tới nơi hôm sau) thì lên từ tối hôm trước ngày đi.
pub fn trip_times(
    depart_date: NaiveDate,
    direction: &str,
    depart_min: i64,
    travel_min: i64,
    days: i64,
    kind: &str,
) -> (DateTime<Utc>, DateTime<Utc>, DateTime<Utc>, DateTime<Utc>) {
    let date = match direction {
        "back" => depart_date + Duration::days(days.max(1) - 1),
        _ if depart_min + travel_min >= 1440 => depart_date - Duration::days(1),
        _ => depart_date,
    };
    // 0:00 giờ Việt Nam của ngày đó, tính ra UTC.
    let midnight = date.and_time(NaiveTime::MIN).and_utc() - Duration::hours(7);
    let depart = midnight + Duration::minutes(depart_min);
    let show_up = depart - Duration::minutes(lead_min(kind));
    let eve = midnight - Duration::days(1) + Duration::hours(20);
    (depart, show_up, eve, show_up - Duration::minutes(30))
}

/// Hẹn 2 tin nhắc cho mỗi vé đi lại của quỹ; bỏ mốc đã qua. Trả số tin đã hẹn.
pub async fn schedule_trip_reminders(
    conn: &mut PgConnection,
    session_id: Uuid,
    fund_id: Uuid,
    now: DateTime<Utc>,
) -> Result<usize, StoreError> {
    type Row = (Uuid, String, String, String, i32, i32, Option<DateTime<Utc>>, i32, String, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT i.id, c.direction, c.kind, c.name, c.depart_min, COALESCE(c.travel_min, 0), t.depart_sim, t.days,
                t.origin, t.destination
           FROM plan_items i JOIN service_catalog c ON c.id = i.catalog_id JOIN trips t ON t.fund_id = i.fund_id
          WHERE i.fund_id = $1 AND c.direction IS NOT NULL AND c.depart_min IS NOT NULL AND i.status <> 'cancelled'",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut n = 0;
    for (item, dir, kind, name, dep, travel, depart_sim, days, origin, destination) in rows {
        let Some(depart_sim) = depart_sim else { continue };
        let day = vn_time(depart_sim).date_naive();
        let (depart, show_up, eve, go) = trip_times(day, &dir, dep.into(), travel.into(), days.into(), &kind);
        let destination = destination.unwrap_or_default();
        let (leg, from) = if dir == "back" { ("Về", destination.as_str()) } else { ("Đi", origin.as_str()) };
        let (date, at, there) = (vn_time(depart).format("%d/%m").to_string(), hhmm(depart), place(&kind));
        let texts = [
            (
                eve,
                format!(
                    "Mai {date} {}: {name} chạy lúc {at} ở {there} {from}. Có mặt trước {}, nhớ mang CCCD.",
                    leg.to_lowercase(),
                    hhmm(show_up)
                ),
            ),
            (
                go,
                format!(
                    "30 phút nữa ra {there} {from} nhé: {leg} {name} chạy lúc {at}, có mặt trước {}.",
                    hhmm(show_up)
                ),
            ),
        ];
        for (when, text) in texts {
            if when <= now {
                continue;
            }
            let payload = json!({ "fund_id": fund_id, "plan_item_id": item, "text": text, "depart_at": depart });
            schedule_job(conn, session_id, Some(fund_id), "trip_remind", when, payload).await?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn flight_out_reminds_evening_before_and_three_hours_before() {
        // Bay 06:15 ngày 02/03 (giờ VN): có mặt 04:15, nhắc 03:45 và 20:00 tối 01/03.
        let (dep, show, eve, go) = trip_times(d("2027-03-02"), "out", 6 * 60 + 15, 50, 3, "flight");
        assert_eq!(vn_time(dep).format("%d/%m %H:%M").to_string(), "02/03 06:15");
        assert_eq!(vn_time(show).format("%H:%M").to_string(), "04:15");
        assert_eq!(vn_time(go).format("%d/%m %H:%M").to_string(), "02/03 03:45");
        assert_eq!(vn_time(eve).format("%d/%m %H:%M").to_string(), "01/03 20:00");
    }

    #[test]
    fn night_bus_out_and_back_on_last_day() {
        // Xe đêm 21:30, 8 giờ (tới hôm sau): lên tối 01/03; nhắc 20:00 tối 28/02 và 20:00 ngày 01/03.
        let (dep, _, eve, go) = trip_times(d("2027-03-02"), "out", 21 * 60 + 30, 480, 3, "bus");
        assert_eq!(vn_time(dep).format("%d/%m %H:%M").to_string(), "01/03 21:30");
        assert_eq!(vn_time(go).format("%d/%m %H:%M").to_string(), "01/03 20:00");
        assert_eq!(vn_time(eve).format("%d/%m %H:%M").to_string(), "28/02 20:00");
        // Chiều về: ngày cuối (đi 3 ngày → 04/03), tàu 08:47, có mặt 07:47, nhắc 07:17.
        let (dep, _, _, go) = trip_times(d("2027-03-02"), "back", 8 * 60 + 47, 493, 3, "train");
        assert_eq!(vn_time(dep).format("%d/%m %H:%M").to_string(), "04/03 08:47");
        assert_eq!(vn_time(go).format("%H:%M").to_string(), "07:17");
    }
}
