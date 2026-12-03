//! Lịch theo giờ Việt Nam: ngày góp, các mốc nhắc, định dạng tiền. Hàm thuần, có test.

use chrono::{DateTime, Datelike, Duration, Utc};

/// Ngày góp hằng tháng (BL §7.2): ngày 5, 09:00 giờ Việt Nam (giờ trong ngày chọn ngoài giờ yên lặng).
pub const COLLECT_DAY: u32 = 5;
const COLLECT_HOUR_VN: u32 = 9;

/// Các ngày góp từ sau `now` tới hạn chốt `lock` (gồm cả `lock`).
pub fn collect_dates(now: DateTime<Utc>, lock: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    let vn = vn_time(now);
    let tz = *vn.offset();
    let Some(mut d) = chrono::NaiveDate::from_ymd_opt(vn.year(), vn.month(), COLLECT_DAY) else { return vec![] };
    let mut out = vec![];
    for _ in 0..36 {
        let at = d
            .and_hms_opt(COLLECT_HOUR_VN, 0, 0)
            .and_then(|t| t.and_local_timezone(tz).single())
            .map(|t| t.with_timezone(&Utc));
        if let Some(at) = at {
            if at > lock {
                break;
            }
            if at > now {
                out.push(at);
            }
        }
        match d.checked_add_months(chrono::Months::new(1)) {
            Some(n) => d = n,
            None => break,
        }
    }
    out
}

/// Kỳ góp của chuyến đi (quyết định 03/12): các ngày góp tháng tới hạn chốt; không còn ngày góp tháng nào (đi gần) thì
/// góp 1 lần đúng hạn chốt. Dùng khi tính số kỳ của một quỹ đã có hạn chốt.
pub fn pay_dates(from: DateTime<Utc>, lock: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    let monthly = collect_dates(from, lock);
    if monthly.is_empty() && lock > from {
        vec![lock]
    } else {
        monthly
    }
}

/// Hạn góp 1 lần khi đi gần: trong 3 ngày, trễ nhất 1 ngày trước ngày đi. `None` khi không kịp (đi trong vòng 1 ngày).
pub fn one_time_due(now: DateTime<Utc>, depart: DateTime<Utc>) -> Option<DateTime<Utc>> {
    Some((now + Duration::days(3)).min(depart - Duration::days(1))).filter(|d| *d > now + Duration::hours(2))
}

/// "góp 1 lần 3.564.000đ" hoặc "góp 1.188.000đ/tháng trong 3 tháng".
pub fn pay_phrase(amount: i64, months: u32) -> String {
    if months <= 1 {
        format!("góp 1 lần {}", fmt_vnd(amount))
    } else {
        format!("góp {}/tháng trong {months} tháng", fmt_vnd(amount))
    }
}

/// Lịch nhắc một kỳ góp tháng (BL §7.2): trước 2 ngày, đúng ngày, quá 3 ngày; bỏ mốc đã qua.
pub fn period_remind_times(due: DateTime<Utc>, now: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    [due - Duration::days(2), due, due + Duration::days(3)].into_iter().filter(|t| *t > now).collect()
}

/// Số tiền kiểu Việt Nam: 1.250.000đ.
pub fn fmt_vnd(v: i64) -> String {
    let s = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}{out}đ", if v < 0 { "-" } else { "" })
}

/// Giờ Việt Nam (UTC+7), dùng cho giờ yên lặng và ngày hiển thị.
pub fn vn_time(t: DateTime<Utc>) -> DateTime<chrono::FixedOffset> {
    t.with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).expect("valid offset"))
}

/// Lịch nhắc quỹ một lần (BL §6.4): trước hạn 2 ngày, đúng hạn, quá hạn 2 ngày; bỏ mốc đã qua.
/// Dịp tang: chỉ một lần, không nhắc quá hạn.
pub fn one_off_remind_times(deadline: DateTime<Utc>, now: DateTime<Utc>, sensitive: bool) -> Vec<DateTime<Utc>> {
    let all = [deadline - Duration::days(2), deadline, deadline + Duration::days(2)];
    let future = all.into_iter().filter(|t| *t > now);
    if sensitive {
        future.filter(|t| *t <= deadline).take(1).collect()
    } else {
        future.collect()
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn near_trip_pays_once() {
        use chrono::TimeZone;
        let now = Utc.with_ymd_and_hms(2026, 12, 10, 3, 0, 0).unwrap();
        // Đi sau 3 ngày (thứ Bảy): không có ngày 5 nào trước hạn chốt → góp 1 lần, hạn 1 ngày trước ngày đi.
        let depart = now + Duration::days(3);
        let due = one_time_due(now, depart).unwrap();
        assert_eq!(due, depart - Duration::days(1));
        assert_eq!(pay_dates(now, due), vec![due]);
        // Đi sau 20 ngày: hạn 3 ngày.
        assert_eq!(one_time_due(now, now + Duration::days(20)), Some(now + Duration::days(3)));
        // Đi ngay trong ngày: không kịp góp.
        assert_eq!(one_time_due(now, now + Duration::hours(20)), None);
        assert_eq!(pay_phrase(3_564_000, 1), "góp 1 lần 3.564.000đ");
        assert_eq!(pay_phrase(1_188_000, 3), "góp 1.188.000đ/tháng trong 3 tháng");
    }
    use super::*;

    #[test]
    fn formats_vnd() {
        assert_eq!(fmt_vnd(920_000), "920.000đ");
        assert_eq!(fmt_vnd(13_750_000), "13.750.000đ");
        assert_eq!(fmt_vnd(500), "500đ");
        assert_eq!(fmt_vnd(-300_000), "-300.000đ");
    }

    #[test]
    fn collect_dates_are_day_5_until_lock() {
        use chrono::TimeZone;
        // 29/11 10:00 giờ VN, đi sau 3 tháng (28/02), chốt trước 14 ngày (14/02) → 05/12, 05/01, 05/02.
        let now = Utc.with_ymd_and_hms(2026, 11, 29, 3, 0, 0).unwrap();
        let lock = Utc.with_ymd_and_hms(2027, 2, 14, 3, 0, 0).unwrap();
        let d = collect_dates(now, lock);
        assert_eq!(d.len(), 3);
        assert_eq!(d[0], Utc.with_ymd_and_hms(2026, 12, 5, 2, 0, 0).unwrap());
        assert_eq!(d[2], Utc.with_ymd_and_hms(2027, 2, 5, 2, 0, 0).unwrap());
        // Hôm nay là ngày 5 lúc 08:00 VN: kỳ hôm nay vẫn tính.
        let early = Utc.with_ymd_and_hms(2026, 12, 5, 1, 0, 0).unwrap();
        assert_eq!(collect_dates(early, lock)[0], d[0]);
    }

    #[test]
    fn remind_times_skip_past_and_limit_sensitive() {
        let now = Utc::now();
        assert_eq!(one_off_remind_times(now + Duration::days(7), now, false).len(), 3);
        assert_eq!(one_off_remind_times(now + Duration::days(1), now, false).len(), 2);
        let s = one_off_remind_times(now + Duration::days(7), now, true);
        assert_eq!(s, vec![now + Duration::days(5)]);
        assert_eq!(one_off_remind_times(now + Duration::days(1), now, true), vec![now + Duration::days(1)]);
    }
}
