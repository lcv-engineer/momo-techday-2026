//! Trạng thái nghĩa vụ góp của một người trong một kỳ (BL §6.3, §8.3).
//!
//! `paid_confirmed` chỉ gồm tiền đã xác nhận: tiền mặt `pending` không được cộng vào.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrangement {
    Installment,
    Deferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Unpaid,
    Partial,
    /// Đang chia đợt hoặc lùi hạn; người khác chỉ thấy "đang hoàn thành phần góp".
    InProgress,
    Paid,
    /// Góp dư hoặc trùng; phần dư thành tín dụng ([`credit`]).
    Over,
}

pub fn status(due: i64, paid_confirmed: i64, arrangement: Option<Arrangement>) -> Status {
    if paid_confirmed > due {
        Status::Over
    } else if paid_confirmed == due {
        Status::Paid
    } else if arrangement.is_some() {
        Status::InProgress
    } else if paid_confirmed <= 0 {
        Status::Unpaid
    } else {
        Status::Partial
    }
}

/// Phần góp dư thành tín dụng của thành viên, không mất đồng nào.
pub fn credit(due: i64, paid_confirmed: i64) -> i64 {
    (paid_confirmed - due).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses() {
        assert_eq!(status(500_000, 0, None), Status::Unpaid);
        assert_eq!(status(500_000, 300_000, None), Status::Partial);
        assert_eq!(status(500_000, 500_000, None), Status::Paid);
        assert_eq!(status(500_000, 1_000_000, None), Status::Over);
        assert_eq!(status(500_000, 0, Some(Arrangement::Installment)), Status::InProgress);
        assert_eq!(status(500_000, 200_000, Some(Arrangement::Deferred)), Status::InProgress);
        // Đã đủ thì là Paid dù đang có thỏa thuận chia đợt.
        assert_eq!(status(500_000, 500_000, Some(Arrangement::Installment)), Status::Paid);
    }

    #[test]
    fn bl_6_7_wedding_example() {
        // Tú góp 500k hai lần: dư 500k thành tín dụng. Hà góp 300k: thiếu 200k.
        assert_eq!(status(500_000, 1_000_000, None), Status::Over);
        assert_eq!(credit(500_000, 1_000_000), 500_000);
        assert_eq!(status(500_000, 300_000, None), Status::Partial);
        assert_eq!(credit(500_000, 300_000), 0);
    }

    #[test]
    fn credit_plus_due_never_loses_money() {
        for paid in [0, 1, 499_999, 500_000, 500_001, 2_000_000] {
            let kept = paid.min(500_000);
            assert_eq!(kept + credit(500_000, paid), paid);
        }
    }
}
