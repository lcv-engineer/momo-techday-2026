//! Đếm phiếu biểu quyết (BL §6.5, mặc định ở BL §13).
//!
//! - Thông qua / bác sớm khi Đồng ý (hoặc Không) > 50% số người có quyền bầu.
//! - Phiếu của người đề xuất được tính, nhưng một mình nó không đủ thông qua sớm.
//! - Hết hạn: không ai phản đối → thông qua; có phản đối → đa số phiếu đã bỏ; hòa → chủ quỹ quyết.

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
pub fn tally(eligible: usize, ballots: &[(Uuid, Choice)], proposer: Uuid, expired: bool) -> Outcome {
    let yes = ballots.iter().filter(|b| b.1 == Choice::Yes).count();
    let no = ballots.len() - yes;
    let yes_others = ballots.iter().filter(|b| b.1 == Choice::Yes && b.0 != proposer).count();
    if 2 * no > eligible {
        return Outcome::Rejected;
    }
    if 2 * yes > eligible && yes_others > 0 {
        return Outcome::Passed;
    }
    if !expired {
        return Outcome::Open;
    }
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
/// - Phương án được quá nửa số người có quyền bầu → thắng sớm.
/// - Hết hạn: phương án nhiều phiếu nhất thắng; hòa hoặc không ai bầu → chủ quỹ quyết.
pub fn tally_options(eligible: usize, counts: &[usize], expired: bool) -> OptionOutcome {
    if let Some(i) = counts.iter().position(|&c| 2 * c > eligible) {
        return OptionOutcome::Won(i);
    }
    if !expired {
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
    fn options_win_early_with_majority_else_plurality_at_expiry() {
        assert_eq!(tally_options(4, &[3, 0], false), OptionOutcome::Won(0));
        assert_eq!(tally_options(4, &[2, 1], false), OptionOutcome::Open);
        assert_eq!(tally_options(4, &[1, 2], true), OptionOutcome::Won(1));
        assert_eq!(tally_options(4, &[1, 1], true), OptionOutcome::OwnerDecides);
        assert_eq!(tally_options(4, &[0, 0], true), OptionOutcome::OwnerDecides);
        assert_eq!(tally_options(0, &[0, 0], true), OptionOutcome::OwnerDecides);
    }

    fn ids(n: u128) -> Vec<Uuid> {
        (1..=n).map(Uuid::from_u128).collect()
    }

    #[test]
    fn passes_early_with_majority_of_eligible() {
        let u = ids(5);
        let b = [(u[0], Yes), (u[1], Yes), (u[2], Yes)];
        assert_eq!(tally(5, &b, u[0], false), Outcome::Passed);
        assert_eq!(tally(5, &b[..2], u[0], false), Outcome::Open);
    }

    #[test]
    fn rejects_early_with_majority_against() {
        let u = ids(5);
        let b = [(u[1], No), (u[2], No), (u[3], No)];
        assert_eq!(tally(5, &b, u[0], false), Outcome::Rejected);
    }

    #[test]
    fn proposer_alone_cannot_pass_early() {
        let u = ids(1);
        assert_eq!(tally(1, &[(u[0], Yes)], u[0], false), Outcome::Open);
        assert_eq!(tally(1, &[(u[0], Yes)], u[0], true), Outcome::Passed);
    }

    #[test]
    fn silence_until_expiry_passes() {
        let u = ids(5);
        assert_eq!(tally(5, &[], u[0], true), Outcome::Passed);
        assert_eq!(tally(5, &[(u[0], Yes)], u[0], true), Outcome::Passed);
    }

    #[test]
    fn expiry_with_objection_uses_majority_of_cast_votes() {
        let u = ids(5);
        assert_eq!(tally(5, &[(u[0], Yes), (u[1], Yes), (u[2], No)], u[0], true), Outcome::Passed);
        assert_eq!(tally(5, &[(u[0], Yes), (u[1], No), (u[2], No)], u[0], true), Outcome::Rejected);
        assert_eq!(tally(5, &[(u[0], Yes), (u[1], No)], u[0], true), Outcome::OwnerDecides);
        assert_eq!(tally(5, &[(u[1], No)], u[0], true), Outcome::Rejected);
    }
}
