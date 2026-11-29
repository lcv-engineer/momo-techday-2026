//! Ngưỡng phải biểu quyết trước khi chi (BL §6.5, Quỹ minh bạch): khoản chi vượt `pct`% số dư hoặc `abs`,
//! lấy mức thấp hơn. Chống chia nhỏ: cộng dồn các khoản cùng người nhận trong 24 giờ.

/// `true` khi khoản chi `amount` (cộng các khoản cùng người nhận trong 24h) vượt ngưỡng.
pub fn needs_vote(amount: i64, balance: i64, pct: i64, abs: i64, same_payee_24h: i64) -> bool {
    let limit = (balance * pct / 100).min(abs);
    amount + same_payee_24h > limit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lower_of_percent_and_absolute() {
        // Số dư 4.600.000: 30% = 1.380.000 < 2.000.000 → ngưỡng 1.380.000.
        assert!(needs_vote(3_000_000, 4_600_000, 30, 2_000_000, 0));
        assert!(!needs_vote(1_380_000, 4_600_000, 30, 2_000_000, 0));
        // Số dư 20.000.000: 30% = 6.000.000 > 2.000.000 → ngưỡng 2.000.000.
        assert!(needs_vote(2_500_000, 20_000_000, 30, 2_000_000, 0));
    }

    #[test]
    fn splitting_is_added_up() {
        assert!(!needs_vote(1_000_000, 20_000_000, 30, 2_000_000, 0));
        assert!(needs_vote(1_000_000, 20_000_000, 30, 2_000_000, 1_500_000));
    }
}
