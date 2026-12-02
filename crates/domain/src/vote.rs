//! Đếm phiếu biểu quyết (BL §6.5, mặc định ở BL §13).
//!
//! - Không đóng sớm (quyết định 02/12): phiếu chỉ tổng kết khi **mọi người có quyền bầu đã bầu** hoặc hết hạn,
//!   để không ai thấy phiếu khóa khi mình chưa kịp bầu.
//! - Tổng kết: không ai phản đối → thông qua; có phản đối → đa số phiếu đã bỏ; hòa → chủ quỹ quyết.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Yes,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Open,
    Passed,
    Rejected,
    OwnerDecides,
}

/// `ballots`: chỉ phiếu của người có quyền bầu, mỗi người tối đa một phiếu (DB có khóa chính).
/// `expired`: người gọi so `sim_now` với `closes_at_sim`, vì `domain` không đọc đồng hồ.
pub fn tally(eligible: usize, ballots: &[(Uuid, Choice)], expired: bool) -> Outcome {
    if !expired && (eligible == 0 || ballots.len() < eligible) {
        return Outcome::Open;
    }
    let yes = ballots.iter().filter(|b| b.1 == Choice::Yes).count();
    let no = ballots.len() - yes;
    match (no, yes.cmp(&no)) {
        (0, _) => Outcome::Passed,
        (_, std::cmp::Ordering::Greater) => Outcome::Passed,
        (_, std::cmp::Ordering::Less) => Outcome::Rejected,
        (_, std::cmp::Ordering::Equal) => Outcome::OwnerDecides,
    }
}

/// Kết quả vote chọn phương án (quyết định 30/11, cách bù tiền sau khi có người rút).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionOutcome {
    Open,
    /// Chỉ số phương án thắng.
    Won(usize),
    OwnerDecides,
}

/// `counts[i]`: số phiếu hợp lệ cho phương án `i`.
/// - Tổng kết khi mọi người có quyền bầu đã bầu, hoặc hết hạn.
/// - Phương án nhiều phiếu nhất thắng; hòa hoặc không ai bầu → chủ quỹ quyết.
pub fn tally_options(eligible: usize, counts: &[usize], expired: bool) -> OptionOutcome {
    let cast: usize = counts.iter().sum();
    if !expired && (eligible == 0 || cast < eligible) {
        return OptionOutcome::Open;
    }
    let max = counts.iter().copied().max().unwrap_or(0);
    if max == 0 || counts.iter().filter(|&&c| c == max).count() > 1 {
        return OptionOutcome::OwnerDecides;
    }
    counts.iter().position(|&c| c == max).map_or(OptionOutcome::OwnerDecides, OptionOutcome::Won)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Choice::*;

    #[test]
    fn options_wait_for_everyone_then_plurality() {
        assert_eq!(tally_options(4, &[3, 0], false), OptionOutcome::Open);
        assert_eq!(tally_options(4, &[3, 1], false), OptionOutcome::Won(0));
        assert_eq!(tally_options(4, &[2, 2], false), OptionOutcome::OwnerDecides);
        assert_eq!(tally_options(4, &[1, 2], true), OptionOutcome::Won(1));
        assert_eq!(tally_options(4, &[1, 1], true), OptionOutcome::OwnerDecides);
        assert_eq!(tally_options(4, &[0, 0], true), OptionOutcome::OwnerDecides);
        assert_eq!(tally_options(0, &[0, 0], false), OptionOutcome::Open);
        assert_eq!(tally_options(0, &[0, 0], true), OptionOutcome::OwnerDecides);
    }

    fn ids(n: u128) -> Vec<Uuid> {
        (1..=n).map(Uuid::from_u128).collect()
    }

    #[test]
    fn majority_does_not_close_early() {
        // 02/12: 2/3 đồng ý mà người thứ ba chưa bầu → vẫn mở.
        let u = ids(5);
        let yes3 = [(u[0], Yes), (u[1], Yes), (u[2], Yes)];
        assert_eq!(tally(5, &yes3, false), Outcome::Open);
        assert_eq!(tally(3, &yes3[..2], false), Outcome::Open);
        let no3 = [(u[1], No), (u[2], No), (u[3], No)];
        assert_eq!(tally(5, &no3, false), Outcome::Open);
    }

    #[test]
    fn closes_when_everyone_voted() {
        let u = ids(3);
        assert_eq!(tally(3, &[(u[0], Yes), (u[1], Yes), (u[2], No)], false), Outcome::Passed);
        assert_eq!(tally(3, &[(u[0], Yes), (u[1], No), (u[2], No)], false), Outcome::Rejected);
        assert_eq!(tally(3, &[(u[0], Yes), (u[1], Yes), (u[2], Yes)], false), Outcome::Passed);
        assert_eq!(tally(2, &[(u[0], Yes), (u[1], No)], false), Outcome::OwnerDecides);
        assert_eq!(tally(1, &[(u[0], Yes)], false), Outcome::Passed);
        assert_eq!(tally(0, &[], false), Outcome::Open);
    }

    #[test]
    fn silence_until_expiry_passes() {
        let u = ids(5);
        assert_eq!(tally(5, &[], true), Outcome::Passed);
        assert_eq!(tally(5, &[(u[0], Yes)], true), Outcome::Passed);
    }

    #[test]
    fn expiry_with_objection_uses_majority_of_cast_votes() {
        let u = ids(5);
        assert_eq!(tally(5, &[(u[0], Yes), (u[1], Yes), (u[2], No)], true), Outcome::Passed);
        assert_eq!(tally(5, &[(u[0], Yes), (u[1], No), (u[2], No)], true), Outcome::Rejected);
        assert_eq!(tally(5, &[(u[0], Yes), (u[1], No)], true), Outcome::OwnerDecides);
        assert_eq!(tally(5, &[(u[1], No)], true), Outcome::Rejected);
    }
}
