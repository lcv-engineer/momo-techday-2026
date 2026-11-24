use crate::{AccountId, Amount};

/// Một dòng sổ cái. Số dư của tài khoản = tổng `delta` của mọi dòng thuộc tài khoản đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posting {
    pub account: AccountId,
    pub delta: i64,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LedgerError {
    #[error("không thể chuyển cho chính mình")]
    SameAccount,
    #[error("số dư không đủ")]
    InsufficientFunds,
}

/// Hai dòng sổ cái cho một lần chuyển. Tổng delta luôn bằng 0.
pub fn transfer_postings(
    from: AccountId,
    to: AccountId,
    amount: Amount,
) -> Result<[Posting; 2], LedgerError> {
    if from == to {
        return Err(LedgerError::SameAccount);
    }
    Ok([
        Posting { account: from, delta: -amount.vnd() },
        Posting { account: to, delta: amount.vnd() },
    ])
}

pub fn ensure_funds(balance: i64, amount: Amount) -> Result<(), LedgerError> {
    if balance < amount.vnd() {
        Err(LedgerError::InsufficientFunds)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use uuid::Uuid;

    proptest! {
        #[test]
        fn postings_always_balance(v in 1i64..=crate::money::MAX_AMOUNT) {
            let a = AccountId(Uuid::new_v4());
            let b = AccountId(Uuid::new_v4());
            let p = transfer_postings(a, b, Amount::new(v).unwrap()).unwrap();
            prop_assert_eq!(p[0].delta + p[1].delta, 0);
            prop_assert_eq!(p[0].account, a);
            prop_assert_eq!(p[1].account, b);
        }
    }

    #[test]
    fn rejects_self_transfer() {
        let a = AccountId(Uuid::new_v4());
        assert_eq!(
            transfer_postings(a, a, Amount::new(1).unwrap()),
            Err(LedgerError::SameAccount)
        );
    }
}
