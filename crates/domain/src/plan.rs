//! Dự toán chuyến đi và mức góp (BL §7.4). Giá các hạng mục do code tra từ seed, không từ LLM.

/// Tổng các hạng mục + dự phòng `buffer_pct`%, phần dự phòng làm tròn lên đồng.
pub fn estimate(items: &[i64], buffer_pct: u32) -> i64 {
    let sum: i64 = items.iter().sum();
    sum + ceil_div(sum * i64::from(buffer_pct), 100)
}

/// Mức góp mỗi người mỗi tháng = dự toán ÷ số người ÷ số tháng, làm tròn lên 10.000đ.
/// `None` khi `people` hoặc `months` bằng 0.
pub fn monthly_amount(total: i64, people: u32, months: u32) -> Option<i64> {
    let parts = i64::from(people) * i64::from(months);
    if parts == 0 {
        return None;
    }
    Some(ceil_div(ceil_div(total, parts), 10_000) * 10_000)
}

/// Phần còn thiếu ở hạn chốt (BL §7.5): dự toán − (đang có trong quỹ + đã mua). Không âm.
pub fn shortfall(total: i64, in_fund: i64, purchased: i64) -> i64 {
    (total - in_fund - purchased).max(0)
}

/// Tiền một hạng mục theo đơn vị giá ở `migrations/0004_seed_dalat.sql`:
/// chỗ ở tính theo đêm cho cả nhóm (đêm = ngày − 1, ít nhất 1); vé tính theo người cho cả chuyến.
pub fn line_cost(kind: &str, price: i64, people: u32, days: u32) -> i64 {
    match kind {
        "stay" => price * i64::from(days.saturating_sub(1).max(1)),
        _ => price * i64::from(people),
    }
}

/// Ăn uống ước tính: giá mỗi người mỗi ngày.
pub fn per_day_cost(per_person_per_day: i64, people: u32, days: u32) -> i64 {
    per_person_per_day * i64::from(people) * i64::from(days)
}

/// Mức góp các kỳ còn lại khi dự toán hoặc số người đổi (có người rút, BL §7.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raise {
    /// Mức góp hiện tại vẫn đủ.
    NotNeeded,
    /// Mức góp mới cho các kỳ còn lại.
    To(i64),
    /// Thiếu tiền nhưng không còn kỳ góp nào trước hạn chốt: phần thiếu xử lý lúc chốt tiền.
    NoPeriodsLeft,
}

/// Mỗi người cần góp `total ÷ people` cho cả chuyến; đã và sẽ góp `monthly × periods_total`.
/// Phần thiếu chia đều cho `periods_left` kỳ còn lại, làm tròn lên 10.000đ.
pub fn raised_monthly(total: i64, people: u32, monthly: i64, periods_total: u32, periods_left: u32) -> Raise {
    if people == 0 {
        return Raise::NotNeeded;
    }
    let extra = ceil_div(total, i64::from(people)) - monthly * i64::from(periods_total);
    if extra <= 0 {
        return Raise::NotNeeded;
    }
    if periods_left == 0 {
        return Raise::NoPeriodsLeft;
    }
    Raise::To(monthly + ceil_div(ceil_div(extra, i64::from(periods_left)), 10_000) * 10_000)
}

/// `i64::div_ceil` chưa ổn định; số tiền ở đây không âm nên dùng công thức thường.
fn ceil_div(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raised_monthly_spreads_gap_over_periods_left() {
        // 5 người, 920k × 3 kỳ; một người rút, dự toán còn 13.250.000 cho 4 người → mỗi người 3.312.500.
        // Thiếu 3.312.500 − 2.760.000 = 552.500, chia 2 kỳ còn lại = 276.250 → làm tròn 280.000.
        assert_eq!(raised_monthly(13_250_000, 4, 920_000, 3, 2), Raise::To(1_200_000));
        assert_eq!(raised_monthly(13_250_000, 4, 920_000, 3, 0), Raise::NoPeriodsLeft);
        assert_eq!(raised_monthly(11_000_000, 4, 920_000, 3, 2), Raise::NotNeeded);
        assert_eq!(raised_monthly(1, 0, 0, 0, 0), Raise::NotNeeded);
    }

    #[test]
    fn bl_7_4_example() {
        // Vé xe 2,5tr + homestay 3tr + ăn 4,5tr + tham quan 2,5tr, dự phòng 10%.
        let total = estimate(&[2_500_000, 3_000_000, 4_500_000, 2_500_000], 10);
        assert_eq!(total, 13_750_000);
        // 13.750.000 ÷ 5 ÷ 3 = 916.667 → 920.000.
        assert_eq!(monthly_amount(total, 5, 3), Some(920_000));
    }

    #[test]
    fn seed_units_give_bl_7_4_example() {
        // Seed Đà Lạt (0004), 5 người, 3 ngày 2 đêm.
        let items = [
            line_cost("bus", 500_000, 5, 3),
            line_cost("stay", 1_500_000, 5, 3),
            per_day_cost(300_000, 5, 3),
            line_cost("ticket", 500_000, 5, 3),
        ];
        assert_eq!(items, [2_500_000, 3_000_000, 4_500_000, 2_500_000]);
        assert_eq!(estimate(&items, 10), 13_750_000);
    }

    #[test]
    fn shortfall_counts_money_in_fund_and_purchases() {
        assert_eq!(shortfall(13_750_000, 8_000_000, 3_000_000), 2_750_000);
        assert_eq!(shortfall(13_750_000, 11_000_000, 3_000_000), 0);
    }

    #[test]
    fn exact_multiple_is_not_rounded_up() {
        assert_eq!(monthly_amount(3_000_000, 5, 3), Some(200_000));
    }

    #[test]
    fn zero_people_or_months() {
        assert_eq!(monthly_amount(1_000_000, 0, 3), None);
        assert_eq!(monthly_amount(1_000_000, 5, 0), None);
    }

    #[test]
    fn buffer_rounds_up() {
        assert_eq!(estimate(&[1_001], 10), 1_001 + 101);
        assert_eq!(estimate(&[], 10), 0);
    }
}
