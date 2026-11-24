//! Hộ Vệ: tính đặc trưng bất thường của một lệnh chuyển, trên lịch sử của chính người dùng.
//!
//! Đặc trưng tính ở đây, một lần, và dùng chung cho cả API lẫn CLI `guardian-features`
//! mà DA dùng để huấn luyện và eval. Trọng số logistic regression nạp từ JSON.

use serde::{Deserialize, Serialize};

use crate::{AccountId, Amount};

/// Một lần chuyển trong quá khứ của chính người dùng.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PastTransfer {
    pub to_account: AccountId,
    pub to_account_number: String,
    pub to_name: String,
    pub amount: Amount,
    /// Số phút trước thời điểm hiện tại (theo đồng hồ sandbox).
    pub minutes_ago: i64,
}

/// Lệnh chuyển đang nháp.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Draft {
    pub to_account: AccountId,
    pub to_account_number: String,
    pub to_name: String,
    pub amount: Amount,
    #[serde(default)]
    pub memo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    AmountSpike,
    ExtraZero,
    NameLookalike,
    AcctTransposition,
    Duplicate,
    NewRecipientLarge,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Features {
    /// số tiền / trung vị các lần chuyển cho người này (hoặc trung vị toàn bộ nếu người mới).
    pub amount_ratio: f64,
    /// Mức thường chuyển nếu nghi gõ thừa số 0 (vd 2.000.000 khi gõ 20.000.000).
    pub extra_zero_of: Option<i64>,
    /// Tên liên hệ quen gần giống nhưng khác tài khoản.
    pub lookalike_of: Option<String>,
    pub acct_transposition: bool,
    pub duplicate: bool,
    pub new_recipient: bool,
    pub new_recipient_large: bool,
}

impl Features {
    pub fn signals(&self) -> Vec<Signal> {
        let mut s = Vec::new();
        if self.extra_zero_of.is_some() {
            s.push(Signal::ExtraZero);
        } else if self.amount_ratio >= 5.0 {
            s.push(Signal::AmountSpike);
        }
        if self.lookalike_of.is_some() {
            s.push(Signal::NameLookalike);
        }
        if self.acct_transposition {
            s.push(Signal::AcctTransposition);
        }
        if self.duplicate {
            s.push(Signal::Duplicate);
        }
        if self.new_recipient_large {
            s.push(Signal::NewRecipientLarge);
        }
        s
    }

    /// Vector đầu vào cho logistic regression; thứ tự phải khớp `Weights::w`.
    pub fn vector(&self) -> [f64; 6] {
        [
            (self.amount_ratio.max(1e-6)).ln(),
            b(self.extra_zero_of.is_some()),
            b(self.lookalike_of.is_some()),
            b(self.acct_transposition),
            b(self.duplicate),
            b(self.new_recipient_large),
        ]
    }
}

fn b(x: bool) -> f64 {
    if x {
        1.0
    } else {
        0.0
    }
}

/// Trọng số do DA huấn luyện (`data/train_guardian.py` xuất ra `guardian_weights.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weights {
    pub w: [f64; 6],
    pub b: f64,
    /// Ngưỡng cảnh báo, chọn để cảnh báo thừa ≤ 3% trên tập dev.
    pub threshold: f64,
}

impl Default for Weights {
    /// Trọng số tạm cho tới khi DA huấn luyện xong.
    fn default() -> Self {
        Self { w: [0.9, 3.0, 2.5, 2.5, 2.0, 1.5], b: -3.5, threshold: 0.5 }
    }
}

impl Weights {
    pub fn score(&self, f: &Features) -> f64 {
        let x = f.vector();
        let z: f64 = self.w.iter().zip(x.iter()).map(|(w, x)| w * x).sum::<f64>() + self.b;
        1.0 / (1.0 + (-z).exp())
    }
}

const DUPLICATE_WINDOW_MIN: i64 = 10;
const LOOKALIKE_MIN_SIMILARITY: f64 = 0.9;

pub fn normalize_name(s: &str) -> String {
    deunicode::deunicode(s).to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn median(mut v: Vec<i64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] as f64 } else { (v[n / 2 - 1] + v[n / 2]) as f64 / 2.0 })
}

fn within(x: i64, target: i64, tolerance: f64) -> bool {
    let t = target as f64;
    (x as f64 - t).abs() <= t * tolerance
}

pub fn compute(draft: &Draft, history: &[PastTransfer]) -> Features {
    let amount = draft.amount.vnd();
    let to_same: Vec<&PastTransfer> = history.iter().filter(|p| p.to_account == draft.to_account).collect();
    let new_recipient = to_same.is_empty();

    let base_amounts: Vec<i64> = if new_recipient {
        history.iter().map(|p| p.amount.vnd()).collect()
    } else {
        to_same.iter().map(|p| p.amount.vnd()).collect()
    };
    let amount_ratio = median(base_amounts.clone()).map(|m| amount as f64 / m).unwrap_or(1.0);

    // Gõ thừa 1–2 số 0: amount / 10^k nằm trong ±10% một mức đã từng chuyển cho người này.
    let extra_zero_of = [10i64, 100].iter().find_map(|k| {
        if amount % k != 0 {
            return None;
        }
        let candidate = amount / k;
        base_amounts.iter().copied().find(|m| within(candidate, *m, 0.10))
    });

    let draft_name = normalize_name(&draft.to_name);
    let lookalike_of = history
        .iter()
        .filter(|p| p.to_account != draft.to_account)
        .find(|p| {
            let n = normalize_name(&p.to_name);
            n != draft_name && strsim::jaro_winkler(&n, &draft_name) >= LOOKALIKE_MIN_SIMILARITY
        })
        .map(|p| p.to_name.clone());

    let acct_transposition = history.iter().any(|p| {
        p.to_account != draft.to_account
            && strsim::damerau_levenshtein(&p.to_account_number, &draft.to_account_number) == 1
    });

    let duplicate = to_same
        .iter()
        .any(|p| p.amount == draft.amount && p.minutes_ago <= DUPLICATE_WINDOW_MIN);

    let p90 = {
        let mut all: Vec<i64> = history.iter().map(|p| p.amount.vnd()).collect();
        all.sort_unstable();
        all.get(((all.len() as f64) * 0.9) as usize).or(all.last()).copied()
    };
    let new_recipient_large = new_recipient && p90.is_some_and(|p| amount > p);

    Features {
        amount_ratio,
        extra_zero_of,
        lookalike_of,
        acct_transposition,
        duplicate,
        new_recipient,
        new_recipient_large,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn amt(v: i64) -> Amount {
        Amount::new(v).unwrap()
    }

    fn history(me: AccountId) -> Vec<PastTransfer> {
        (0..6)
            .map(|i| PastTransfer {
                to_account: me,
                to_account_number: "0901234567".into(),
                to_name: "Nguyễn Văn An".into(),
                amount: amt(2_000_000),
                minutes_ago: 60 * 24 * 30 * (i + 1),
            })
            .collect()
    }

    #[test]
    fn catches_extra_zero() {
        let mom = AccountId(Uuid::new_v4());
        let d = Draft { to_account: mom, to_account_number: "0901234567".into(), to_name: "Nguyễn Văn An".into(), amount: amt(20_000_000), memo: String::new() };
        let f = compute(&d, &history(mom));
        assert_eq!(f.extra_zero_of, Some(2_000_000));
        assert!(Weights::default().score(&f) > 0.5);
    }

    #[test]
    fn catches_lookalike_and_transposition() {
        let mom = AccountId(Uuid::new_v4());
        let stranger = AccountId(Uuid::new_v4());
        let d = Draft { to_account: stranger, to_account_number: "0901234576".into(), to_name: "Nguyễn Văn Anh".into(), amount: amt(2_000_000), memo: String::new() };
        let f = compute(&d, &history(mom));
        assert_eq!(f.lookalike_of.as_deref(), Some("Nguyễn Văn An"));
        assert!(f.acct_transposition);
    }

    #[test]
    fn normal_transfer_is_quiet() {
        let mom = AccountId(Uuid::new_v4());
        let d = Draft { to_account: mom, to_account_number: "0901234567".into(), to_name: "Nguyễn Văn An".into(), amount: amt(2_000_000), memo: String::new() };
        let f = compute(&d, &history(mom));
        assert!(f.signals().is_empty());
        assert!(Weights::default().score(&f) < 0.5);
    }
}
