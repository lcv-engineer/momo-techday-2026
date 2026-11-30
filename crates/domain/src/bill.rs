//! Chia bill (BL §7.6, D11; TS §3).
//!
//! Ngoại lệ ("t không uống bia", "trưa nay C không đi") và món đã nhận được áp sẵn vào từng món
//! (`claimed`, `excluded`) và vào danh sách người có mặt (`present`) trước khi gọi [`split`].
//!
//! Quy tắc:
//! - Món có người nhận chỉ chia cho người nhận. Món riêng nhận chưa đủ phần (2 bún bò, 1 người nhận) → hỏi lại;
//!   sau hạn nhận (`claims_closed`) phần chưa ai nhận chia đều cho người có mặt.
//! - Món chung (và mọi món ở chế độ chia đều) chia cho người có mặt, trừ người đã loại khỏi món đó.
//! - VAT, phí phục vụ, giảm giá phân bổ theo tỷ lệ tiền món: chia số đã trả (`amount`) theo tiền món mỗi người,
//!   nên tổng phần chia luôn bằng `amount`.
//! - Tổng các món + phần phụ lệch tổng in trên bill quá 1.000đ, hoặc tổng bill lệch số nhập quá 1% → hỏi lại.

use serde::Serialize;
use uuid::Uuid;

use crate::UserId;

/// Tổng món lệch tổng bill tối đa 1.000đ (BL §7.6).
pub const TOTAL_TOLERANCE: i64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Equal,
    Items,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Shared,
    Personal,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: Uuid,
    pub qty: i64,
    /// Đơn giá một phần, đồng.
    pub price: i64,
    pub kind: Kind,
    pub claimed: Vec<UserId>,
    pub excluded: Vec<UserId>,
}

#[derive(Debug, Clone)]
pub struct Bill {
    /// Số đã trả (người dùng nhập), là số được chia.
    pub amount: i64,
    /// Tổng in trên bill; `None` khi chưa đọc được.
    pub receipt_total: Option<i64>,
    pub vat: i64,
    pub service: i64,
    pub discount: i64,
    pub items: Vec<Item>,
    pub present: Vec<UserId>,
    pub claims_closed: bool,
}

/// Điều agent phải hỏi lại trước khi chốt phần chia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Question {
    /// Chế độ theo món nhưng chưa có món nào.
    NoItems,
    /// Không còn ai có mặt để chia.
    NobodyPresent,
    /// Tổng món + phần phụ lệch tổng in trên bill quá 1.000đ: sửa tay các món.
    TotalMismatch { items_total: i64, receipt_total: i64 },
    /// Tổng bill lệch số nhập quá 1%.
    AmountMismatch { amount: i64, receipt_total: i64 },
    /// Món riêng còn `units` phần chưa ai nhận.
    Unclaimed { item_id: Uuid, units: i64 },
    /// Mọi người có mặt đều đã loại khỏi món này.
    NobodyFor { item_id: Uuid },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Share {
    pub user_id: Uuid,
    pub amount: i64,
}

/// Tổng các món + VAT + phí − giảm giá.
pub fn computed_total(bill: &Bill) -> i64 {
    bill.items.iter().map(|i| i.qty * i.price).sum::<i64>() + bill.vat + bill.service - bill.discount
}

/// Phần của từng người (theo thứ tự `present`, rồi người nhận món mà không có trong `present`), hoặc các câu hỏi.
pub fn split(bill: &Bill, mode: Mode) -> Result<Vec<Share>, Vec<Question>> {
    let mut questions = vec![];
    if bill.present.is_empty() {
        return Err(vec![Question::NobodyPresent]);
    }
    if !bill.items.is_empty() {
        let computed = computed_total(bill);
        let receipt_total = bill.receipt_total.unwrap_or(computed);
        if (computed - receipt_total).abs() > TOTAL_TOLERANCE {
            questions.push(Question::TotalMismatch { items_total: computed, receipt_total });
        }
        if (receipt_total - bill.amount).abs() * 100 > bill.amount {
            questions.push(Question::AmountMismatch { amount: bill.amount, receipt_total });
        }
    } else if mode == Mode::Items {
        questions.push(Question::NoItems);
    }

    // Tiền món của từng người (trọng số), theo thứ tự xuất hiện.
    let mut weights: Vec<(UserId, i64)> = bill.present.iter().map(|u| (*u, 0)).collect();
    let mut add = |people: &[UserId], amount: i64| {
        for (u, a) in people.iter().zip(allocate(amount, &vec![1; people.len()])) {
            match weights.iter_mut().find(|(w, _)| w == u) {
                Some((_, w)) => *w += a,
                None => weights.push((*u, a)),
            }
        }
    };
    for item in &bill.items {
        let line = item.qty * item.price;
        let sharers: Vec<UserId> = bill.present.iter().filter(|u| !item.excluded.contains(u)).copied().collect();
        let claimers: Vec<UserId> = item.claimed.iter().filter(|u| !item.excluded.contains(u)).copied().collect();
        let personal = mode == Mode::Items && item.kind == Kind::Personal;

        let unclaimed_units = if !claimers.is_empty() {
            // Mỗi người nhận một phần; nhiều người nhận hơn số phần thì họ chia nhau cả món.
            let units = (claimers.len() as i64).min(item.qty);
            let left = if personal { item.qty - units } else { 0 };
            add(&claimers, line - left * item.price);
            left
        } else if personal {
            item.qty
        } else {
            0
        };
        let rest = if claimers.is_empty() && !personal { line } else { unclaimed_units * item.price };
        if rest == 0 {
            continue;
        }
        if personal && unclaimed_units > 0 && !bill.claims_closed {
            questions.push(Question::Unclaimed { item_id: item.id, units: unclaimed_units });
        } else if sharers.is_empty() {
            questions.push(Question::NobodyFor { item_id: item.id });
        } else {
            add(&sharers, rest);
        }
    }
    if !questions.is_empty() {
        return Err(questions);
    }

    let total_weight: i64 = weights.iter().map(|(_, w)| w).sum();
    let parts: Vec<i64> = if total_weight > 0 {
        weights.iter().map(|(_, w)| *w).collect()
    } else {
        // Chia đều không có món (hoặc món 0đ): chia đều cho người có mặt.
        weights.iter().map(|(u, _)| i64::from(bill.present.contains(u))).collect()
    };
    let shares = weights
        .iter()
        .zip(allocate(bill.amount, &parts))
        .filter(|(_, a)| *a > 0)
        .map(|((u, _), a)| Share { user_id: u.0, amount: a })
        .collect();
    Ok(shares)
}

/// Chia `total` theo tỷ lệ `weights`, phần dư theo phần lẻ lớn nhất (cùng lẻ thì người đứng trước); tổng luôn bằng `total`.
fn allocate(total: i64, weights: &[i64]) -> Vec<i64> {
    let sum: i128 = weights.iter().map(|w| i128::from(*w)).sum();
    if sum == 0 {
        return vec![0; weights.len()];
    }
    let mut out: Vec<i64> = weights.iter().map(|w| (i128::from(total) * i128::from(*w) / sum) as i64).collect();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(i128::from(total) * i128::from(weights[i]) % sum));
    let left = total - out.iter().sum::<i64>();
    for &i in order.iter().take(left as usize) {
        out[i] += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn u(n: u128) -> UserId {
        UserId(Uuid::from_u128(n))
    }

    fn item(n: u128, qty: i64, price: i64, kind: Kind) -> Item {
        Item { id: Uuid::from_u128(100 + n), qty, price, kind, claimed: vec![], excluded: vec![] }
    }

    fn bill(amount: i64, items: Vec<Item>, present: Vec<UserId>) -> Bill {
        Bill { amount, receipt_total: None, vat: 0, service: 0, discount: 0, items, present, claims_closed: false }
    }

    fn amounts(s: &[Share]) -> Vec<i64> {
        s.iter().map(|x| x.amount).collect()
    }

    #[test]
    fn equal_without_items_splits_amount() {
        let b = bill(1_000_000, vec![], vec![u(1), u(2), u(3)]);
        assert_eq!(amounts(&split(&b, Mode::Equal).unwrap()), vec![333_334, 333_333, 333_333]);
        assert_eq!(split(&b, Mode::Items), Err(vec![Question::NoItems]));
    }

    #[test]
    fn beer_only_for_two_and_vat_follows_items() {
        // Lẩu 600k chung 3 người, bia 200k chỉ A và B; VAT 80k → tổng 880k.
        let mut beer = item(2, 4, 50_000, Kind::Shared);
        beer.claimed = vec![u(1), u(2)];
        let mut b = bill(880_000, vec![item(1, 1, 600_000, Kind::Shared), beer], vec![u(1), u(2), u(3)]);
        b.vat = 80_000;
        b.receipt_total = Some(880_000);
        // Tiền món: A 300k, B 300k, C 200k → theo tỷ lệ của 880k.
        assert_eq!(amounts(&split(&b, Mode::Items).unwrap()), vec![330_000, 330_000, 220_000]);
    }

    #[test]
    fn exclusion_removes_person_from_shared_item() {
        let mut beer = item(2, 1, 300_000, Kind::Shared);
        beer.excluded = vec![u(3)];
        let b = bill(600_000, vec![item(1, 1, 300_000, Kind::Shared), beer], vec![u(1), u(2), u(3)]);
        assert_eq!(amounts(&split(&b, Mode::Equal).unwrap()), vec![250_000, 250_000, 100_000]);
    }

    #[test]
    fn two_bowls_one_claimer_asks_then_splits_after_timeout() {
        let mut bun = item(1, 2, 50_000, Kind::Personal);
        bun.claimed = vec![u(1)];
        let mut b = bill(100_000, vec![bun], vec![u(1), u(2)]);
        assert_eq!(split(&b, Mode::Items), Err(vec![Question::Unclaimed { item_id: Uuid::from_u128(101), units: 1 }]));
        b.claims_closed = true;
        // A: 50k của mình + 25k phần chia đều; B: 25k.
        assert_eq!(amounts(&split(&b, Mode::Items).unwrap()), vec![75_000, 25_000]);
        // Chế độ chia đều: món riêng coi như món chung với người chưa nhận.
        b.claims_closed = false;
        assert!(split(&b, Mode::Equal).is_ok());
    }

    #[test]
    fn mismatches_are_questions() {
        let mut b = bill(500_000, vec![item(1, 1, 400_000, Kind::Shared)], vec![u(1)]);
        b.receipt_total = Some(500_000);
        assert_eq!(
            split(&b, Mode::Equal),
            Err(vec![Question::TotalMismatch { items_total: 400_000, receipt_total: 500_000 }])
        );
        let mut b = bill(500_000, vec![item(1, 1, 450_000, Kind::Shared)], vec![u(1)]);
        b.receipt_total = Some(450_000);
        assert_eq!(
            split(&b, Mode::Equal),
            Err(vec![Question::AmountMismatch { amount: 500_000, receipt_total: 450_000 }])
        );
        // Lệch trong 1.000đ và trong 1%: chốt được.
        let mut b = bill(450_500, vec![item(1, 1, 450_000, Kind::Shared)], vec![u(1)]);
        b.receipt_total = Some(450_900);
        assert!(split(&b, Mode::Equal).is_ok());
    }

    #[test]
    fn nobody_left_for_item_is_a_question() {
        let mut beer = item(1, 1, 100_000, Kind::Shared);
        beer.excluded = vec![u(1)];
        let b = bill(100_000, vec![beer], vec![u(1)]);
        assert_eq!(split(&b, Mode::Equal), Err(vec![Question::NobodyFor { item_id: Uuid::from_u128(101) }]));
    }

    proptest! {
        #[test]
        fn shares_always_sum_to_amount(
            prices in proptest::collection::vec((1i64..5, 0i64..2_000_000, any::<bool>(), 0usize..4), 0..8),
            people in 1u128..6,
            vat in 0i64..200_000,
        ) {
            let present: Vec<UserId> = (1..=people).map(u).collect();
            let items: Vec<Item> = prices.iter().enumerate().map(|(n, (qty, price, personal, claim))| {
                let mut it = item(n as u128, *qty, *price, if *personal { Kind::Personal } else { Kind::Shared });
                it.claimed = present.iter().take(*claim).copied().collect();
                it
            }).collect();
            let mut b = bill(1, items, present);
            b.vat = vat;
            b.amount = computed_total(&b).max(1);
            b.claims_closed = true;
            if let Ok(shares) = split(&b, Mode::Items) {
                prop_assert_eq!(shares.iter().map(|s| s.amount).sum::<i64>(), b.amount);
                prop_assert!(shares.iter().all(|s| s.amount > 0));
            }
        }
    }
}
