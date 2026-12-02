//! Ngân sách sống (BL §7.6): mỗi sáng khi đang đi, mỗi người còn tiêu được bao nhiêu hôm nay.

/// X = (dự toán còn lại của các hạng mục chi tại chỗ ÷ số ngày còn lại) ÷ số người, làm tròn xuống 10.000đ.
/// Dự toán còn lại không tính dự phòng (quyết định 30/11); âm (đã chi quá) thì là 0.
pub fn daily(remaining: i64, days_left: i64, people: i64) -> i64 {
    if remaining <= 0 || days_left <= 0 || people <= 0 {
        return 0;
    }
    remaining / days_left / people / 10_000 * 10_000
}

/// Phần của người quẹt trong một khoản quẹt (tính vào hạn mức ngày, quyết định 30/11):
/// khoản chung chia đều cho `present` người có mặt, làm tròn lên; khoản riêng (`present` = 1) tính đủ.
pub fn swiper_share(amount: i64, present: i64) -> i64 {
    if present <= 1 {
        return amount;
    }
    (amount + present - 1) / present
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_swipe_counts_own_share() {
        assert_eq!(swiper_share(1_200_000, 5), 240_000);
        assert_eq!(swiper_share(100_000, 3), 33_334);
        assert_eq!(swiper_share(50_000, 1), 50_000);
    }

    #[test]
    fn dalat_first_day() {
        // Ăn uống 4.500.000 + vé tham quan chưa mua 2.500.000, 3 ngày, 5 người.
        assert_eq!(daily(4_500_000, 3, 5), 300_000);
        assert_eq!(daily(7_000_000, 3, 5), 460_000); // 466.666 → 460.000
    }

    #[test]
    fn overspent_or_no_days_is_zero() {
        assert_eq!(daily(-200_000, 2, 5), 0);
        assert_eq!(daily(1_000_000, 0, 5), 0);
        assert_eq!(daily(1_000_000, 2, 0), 0);
    }
}
