//! Số dư từng người khi tất toán (BL §7.7).
//!
//! Đã góp = góp vào quỹ + tiền tự ứng. Đã tiêu = tổng phần chịu trong các khoản chi
//! (phần chia do `bill::split` tính). Số dư = đã góp − đã tiêu.
//! Bất biến: tổng số dư = tiền quỹ còn lại.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::UserId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Balance {
    pub user: UserId,
    pub contributed: i64,
    pub spent: i64,
    pub balance: i64,
}

/// Mỗi đầu vào là danh sách `(người, số tiền)`, một người có thể xuất hiện nhiều lần.
/// Kết quả xếp theo `UserId` để ổn định.
pub fn balances(contribs: &[(UserId, i64)], advances: &[(UserId, i64)], shares: &[(UserId, i64)]) -> Vec<Balance> {
    let mut acc: BTreeMap<uuid::Uuid, (i64, i64)> = BTreeMap::new();
    for (u, a) in contribs.iter().chain(advances) {
        acc.entry(u.0).or_default().0 += a;
    }
    for (u, a) in shares {
        acc.entry(u.0).or_default().1 += a;
    }
    acc.into_iter()
        .map(|(id, (contributed, spent))| Balance {
            user: UserId(id),
            contributed,
            spent,
            balance: contributed - spent,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use uuid::Uuid;

    fn users(n: u128) -> Vec<UserId> {
        (1..=n).map(|i| UserId(Uuid::from_u128(i))).collect()
    }

    fn by_user(bs: &[Balance]) -> Vec<i64> {
        bs.iter().map(|b| b.balance).collect()
    }

    #[test]
    fn bl_7_7_example_1() {
        let u = users(4);
        let (a, b, c, d) = (u[0], u[1], u[2], u[3]);
        let contribs = [(a, 3_000_000), (b, 3_000_000), (c, 3_000_000), (d, 1_500_000)];
        let mut shares = vec![];
        for x in [a, b, c, d] {
            shares.push((x, 1_500_000)); // homestay 6tr / 4
            shares.push((x, 300_000)); // lẩu 1,2tr / 4
        }
        shares.push((a, 200_000)); // bia 400k cho A, B
        shares.push((b, 200_000));

        let bs = balances(&contribs, &[], &shares);
        assert_eq!(by_user(&bs), vec![1_000_000, 1_000_000, 1_200_000, -300_000]);
        // Quỹ: thu 10,5tr − chi 7,6tr = 2,9tr.
        assert_eq!(bs.iter().map(|b| b.balance).sum::<i64>(), 10_500_000 - 7_600_000);
    }

    #[test]
    fn bl_7_7_example_2_with_advances() {
        let u = users(5);
        let (an, binh, chi, dung, en) = (u[0], u[1], u[2], u[3], u[4]);
        let contribs: Vec<_> = u.iter().map(|&x| (x, 4_800_000)).collect();
        let advances = [(an, 1_000_000), (binh, 1_500_000)];
        let mut shares = vec![];
        for &x in &u {
            shares.push((x, 4_200_000)); // quỹ trả 21tr cho cả 5
            shares.push((x, 200_000)); // An ứng taxi 1tr cho cả 5
        }
        for x in [an, binh, chi] {
            shares.push((x, 500_000)); // Bình ứng lặn biển 1,5tr cho 3 người
        }

        let bs = balances(&contribs, &advances, &shares);
        assert_eq!(by_user(&bs), vec![900_000, 1_400_000, -100_000, 400_000, 400_000]);
        assert_eq!(bs[0].user, an);
        assert_eq!(bs[3].user, dung);
        assert_eq!(bs[4].user, en);
        // Quỹ còn 24tr − 21tr = 3tr.
        assert_eq!(bs.iter().map(|b| b.balance).sum::<i64>(), 3_000_000);
    }

    proptest! {
        // Σ số dư = Σ góp − Σ chi từ quỹ, khi mọi khoản ứng đều được chia hết cho các thành viên.
        #[test]
        fn sum_of_balances_equals_fund_remaining(
            contribs in prop::collection::vec((0u128..5, 1i64..10_000_000), 0..20),
            fund_spend in prop::collection::vec((0u128..5, 1i64..5_000_000), 0..20),
            advances in prop::collection::vec((0u128..5, 0u128..5, 1i64..5_000_000), 0..10),
        ) {
            let id = |i: u128| UserId(Uuid::from_u128(i + 1));
            let c: Vec<_> = contribs.iter().map(|&(u, a)| (id(u), a)).collect();
            let adv: Vec<_> = advances.iter().map(|&(payer, _, a)| (id(payer), a)).collect();
            let mut shares: Vec<_> = fund_spend.iter().map(|&(u, a)| (id(u), a)).collect();
            shares.extend(advances.iter().map(|&(_, bearer, a)| (id(bearer), a)));

            let total: i64 = balances(&c, &adv, &shares).iter().map(|b| b.balance).sum();
            let fund_remaining = c.iter().map(|x| x.1).sum::<i64>() - fund_spend.iter().map(|x| x.1).sum::<i64>();
            prop_assert_eq!(total, fund_remaining);
        }
    }
}
