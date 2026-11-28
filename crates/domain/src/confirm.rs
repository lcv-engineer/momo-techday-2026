//! Bước xác nhận trước khi tất toán (BL §6.7, mặc định ở BL §13).
//!
//! Tất cả bấm OK → Ready. Hết hạn (mặc định 48h) mà không ai bấm "Sai chỗ này" → Ready.
//! Có "Sai chỗ này" → Disputed, chưa được trả tiền.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confirm {
    Ok,
    Dispute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    Ready,
    Waiting,
    Disputed,
}

/// `confirms`: mỗi thành viên đã bấm tối đa một lựa chọn (DB có khóa chính `(fund_id, user_id)`).
/// `deadline_passed`: người gọi so `sim_now` với hạn, vì `domain` không đọc đồng hồ.
pub fn ready(members: usize, confirms: &[Confirm], deadline_passed: bool) -> Readiness {
    if confirms.contains(&Confirm::Dispute) {
        Readiness::Disputed
    } else if confirms.len() >= members || deadline_passed {
        Readiness::Ready
    } else {
        Readiness::Waiting
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Confirm::*;

    #[test]
    fn all_ok_is_ready() {
        assert_eq!(ready(3, &[Ok, Ok, Ok], false), Readiness::Ready);
    }

    #[test]
    fn silence_until_deadline_counts_as_ok() {
        assert_eq!(ready(3, &[Ok], false), Readiness::Waiting);
        assert_eq!(ready(3, &[Ok], true), Readiness::Ready);
        assert_eq!(ready(3, &[], true), Readiness::Ready);
    }

    #[test]
    fn any_dispute_blocks_even_after_deadline() {
        assert_eq!(ready(3, &[Ok, Dispute], false), Readiness::Disputed);
        assert_eq!(ready(3, &[Ok, Dispute, Ok], true), Readiness::Disputed);
    }
}
