//! Guard cho đầu ra AI (TS §5, ai-agents §15.1 mục 4): số tiền AI trả về phải có trong câu người dùng.
//!
//! [`amounts_in`] đọc các số tiền người Việt hay viết: `3tr`, `3 triệu`, `2,5tr`, `500k`, `500 nghìn`,
//! `3.000.000đ`, `3000000`. Chỉ lấy số có đơn vị tiền, hoặc từ 1.000 trở lên, để "5 người", "3 ngày" không tính.

/// Mọi số tiền (đồng) xuất hiện trong `text`.
pub fn amounts_in(text: &str) -> Vec<i64> {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() || (i > 0 && chars[i - 1].is_alphanumeric()) {
            i += 1;
            continue;
        }
        // Phần số: chữ số và dấu . , giữa các chữ số.
        let start = i;
        while i < chars.len()
            && (chars[i].is_ascii_digit()
                || ((chars[i] == '.' || chars[i] == ',') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())))
        {
            i += 1;
        }
        let num: String = chars[start..i].iter().collect();
        let mut j = i;
        while j < chars.len() && chars[j] == ' ' {
            j += 1;
        }
        let rest: String = chars[j..].iter().take(6).collect();
        let unit = unit_of(&rest);
        if let Some(mut v) = value(&num, unit) {
            if unit == Unit::Million {
                v += million_tail(&chars, j + rest.chars().take_while(|c| c.is_alphabetic()).count());
            }
            if unit != Unit::None || v >= 1_000 {
                out.push(v);
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Million,
    Thousand,
    Dong,
    None,
}

fn unit_of(rest: &str) -> Unit {
    let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
    match word.as_str() {
        "tr" | "triệu" | "trieu" | "củ" | "m" => Unit::Million,
        "k" | "nghìn" | "ngàn" | "nghin" | "ngan" => Unit::Thousand,
        "đ" | "d" | "đồng" | "dong" | "vnd" | "vnđ" => Unit::Dong,
        _ => Unit::None,
    }
}

/// Phần lẻ sau đơn vị triệu: "3tr5" → 500.000, "3tr25" → 250.000, "3 triệu rưỡi" → 500.000.
fn million_tail(chars: &[char], at: usize) -> i64 {
    let digits: String = chars[at.min(chars.len())..].iter().take_while(|c| c.is_ascii_digit()).collect();
    if (1..=2).contains(&digits.len()) && !chars.get(at + digits.len()).is_some_and(|c| c.is_alphabetic()) {
        return digits.parse::<i64>().unwrap_or(0) * (1_000_000 / 10_i64.pow(digits.len() as u32));
    }
    if !digits.is_empty() {
        return 0;
    }
    let word: String =
        chars[at.min(chars.len())..].iter().skip_while(|c| **c == ' ').take_while(|c| c.is_alphabetic()).collect();
    if word == "rưỡi" || word == "ruoi" {
        500_000
    } else {
        0
    }
}

fn value(num: &str, unit: Unit) -> Option<i64> {
    let scale = match unit {
        Unit::Million => 1_000_000,
        Unit::Thousand => 1_000,
        Unit::Dong | Unit::None => 1,
    };
    let seps: Vec<usize> = num.char_indices().filter(|(_, c)| *c == '.' || *c == ',').map(|(i, _)| i).collect();
    // "2,5tr" / "1.5k": một dấu, 1–2 chữ số sau → phần thập phân. Còn lại dấu là ngăn cách hàng nghìn.
    if scale > 1 && seps.len() == 1 && (1..=2).contains(&(num.len() - seps[0] - 1)) {
        let (int, frac) = num.split_at(seps[0]);
        let frac = &frac[1..];
        let int: i64 = int.parse().ok()?;
        let frac_v: i64 = frac.parse().ok()?;
        let frac_scale = scale / 10_i64.pow(frac.len() as u32);
        return Some(int * scale + frac_v * frac_scale);
    }
    let digits: String = num.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<i64>().ok()?.checked_mul(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_common_vietnamese_amounts() {
        assert_eq!(amounts_in("budget 3tr/người"), vec![3_000_000]);
        assert_eq!(amounts_in("mỗi người 3 triệu"), vec![3_000_000]);
        assert_eq!(amounts_in("góp 500k nhé"), vec![500_000]);
        assert_eq!(amounts_in("500 nghìn"), vec![500_000]);
        assert_eq!(amounts_in("2,5tr"), vec![2_500_000]);
        assert_eq!(amounts_in("1.5k"), vec![1_500]);
        assert_eq!(amounts_in("3.000.000đ"), vec![3_000_000]);
        assert_eq!(amounts_in("3000000"), vec![3_000_000]);
    }

    #[test]
    fn reads_million_tails() {
        assert_eq!(amounts_in("budget 3tr5"), vec![3_500_000]);
        assert_eq!(amounts_in("3tr25/người"), vec![3_250_000]);
        assert_eq!(amounts_in("3 triệu rưỡi"), vec![3_500_000]);
        assert_eq!(amounts_in("3tr ruoi"), vec![3_500_000]);
        assert_eq!(amounts_in("3tr 2 ngày"), vec![3_000_000]);
    }

    #[test]
    fn ignores_counts_and_codes() {
        let s = "Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, chia theo món, đi sau 3 tháng";
        assert_eq!(amounts_in(s), vec![3_000_000]);
        assert!(amounts_in("mã AB12CD").is_empty());
    }
}
