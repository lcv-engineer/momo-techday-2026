use std::fmt;

use serde::{Deserialize, Serialize};

/// Số tiền VND, luôn > 0, tính bằng đồng.
///
/// Deserialize đi qua [`Amount::new`], nên JSON có số âm hoặc 0 sẽ bị từ chối.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct Amount(i64);

/// Trần một giao dịch trong sandbox (500 triệu), đủ cho mọi kịch bản demo.
pub const MAX_AMOUNT: i64 = 500_000_000;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MoneyError {
    #[error("số tiền phải lớn hơn 0")]
    NotPositive,
    #[error("số tiền vượt trần {MAX_AMOUNT} đồng")]
    TooLarge,
}

impl Amount {
    pub fn new(vnd: i64) -> Result<Self, MoneyError> {
        if vnd <= 0 {
            Err(MoneyError::NotPositive)
        } else if vnd > MAX_AMOUNT {
            Err(MoneyError::TooLarge)
        } else {
            Ok(Self(vnd))
        }
    }

    pub fn vnd(self) -> i64 {
        self.0
    }
}

impl TryFrom<i64> for Amount {
    type Error = MoneyError;
    fn try_from(v: i64) -> Result<Self, Self::Error> {
        Self::new(v)
    }
}

impl From<Amount> for i64 {
    fn from(a: Amount) -> i64 {
        a.0
    }
}

impl fmt::Display for Amount {
    /// `2000000` → `2.000.000đ`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.0.to_string();
        let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push('.');
            }
            out.push(ch);
        }
        write!(f, "{out}đ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_positive() {
        assert_eq!(Amount::new(0), Err(MoneyError::NotPositive));
        assert_eq!(Amount::new(-5), Err(MoneyError::NotPositive));
        assert!(serde_json::from_str::<Amount>("-1").is_err());
    }

    #[test]
    fn formats_vietnamese_style() {
        assert_eq!(Amount::new(2_000_000).unwrap().to_string(), "2.000.000đ");
        assert_eq!(Amount::new(500).unwrap().to_string(), "500đ");
    }
}
