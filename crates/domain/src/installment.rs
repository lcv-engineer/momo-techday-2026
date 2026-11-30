//! Chia đợt phần còn thiếu (BL §8.3, TS §3; quyết định 30/11: 2 hoặc 3 đợt, cách nhau 7 ngày).
//!
//! Tổng các đợt luôn bằng phần còn thiếu. Mỗi đợt làm tròn xuống 1.000đ, phần lẻ dồn vào đợt cuối.

/// Số tiền từng đợt; `None` khi số đợt không phải 2 hoặc 3, hoặc phần còn thiếu quá nhỏ để chia.
pub fn split(remaining: i64, parts: u32) -> Option<Vec<i64>> {
    if !(2..=3).contains(&parts) || remaining <= 0 {
        return None;
    }
    let n = i64::from(parts);
    let base = remaining / n / 1_000 * 1_000;
    if base == 0 {
        return None;
    }
    let mut out = vec![base; parts as usize];
    out[parts as usize - 1] = remaining - base * (n - 1);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn examples() {
        assert_eq!(split(920_000, 2), Some(vec![460_000, 460_000]));
        assert_eq!(split(920_000, 3), Some(vec![306_000, 306_000, 308_000]));
        assert_eq!(split(500, 2), None);
        assert_eq!(split(920_000, 4), None);
    }

    proptest! {
        #[test]
        fn parts_sum_to_remaining_and_round_to_1000(remaining in 2_000i64..100_000_000, parts in 2u32..=3) {
            let s = split(remaining, parts).unwrap();
            prop_assert_eq!(s.iter().sum::<i64>(), remaining);
            prop_assert!(s[..s.len() - 1].iter().all(|a| a % 1_000 == 0 && *a > 0));
            prop_assert!(*s.last().unwrap() >= s[0]);
        }
    }
}
