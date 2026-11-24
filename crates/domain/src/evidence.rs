//! Chuỗi bằng chứng: mỗi `case_event` mang hash của event trước, nên không sửa được
//! một mốc thời gian mà không làm gãy cả chuỗi phía sau.

use sha2::{Digest, Sha256};

/// Hash của event đầu tiên trong chuỗi dùng `GENESIS` làm `prev_hash`.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// `sha256(prev_hash | event_type | payload_json | at_real_rfc3339)`, dạng hex.
pub fn chain_hash(prev_hash: &str, event_type: &str, payload_json: &str, at_real_rfc3339: &str) -> String {
    let mut h = Sha256::new();
    for part in [prev_hash, event_type, payload_json, at_real_rfc3339] {
        h.update(part.as_bytes());
        h.update(b"|");
    }
    hex::encode(h.finalize())
}

/// Một dòng đã lưu, dùng để kiểm tra lại cả chuỗi.
pub struct StoredEvent<'a> {
    pub event_type: &'a str,
    pub payload_json: &'a str,
    pub at_real_rfc3339: &'a str,
    pub prev_hash: &'a str,
    pub hash: &'a str,
}

/// Trả về vị trí event đầu tiên bị sửa, hoặc `None` nếu chuỗi còn nguyên.
pub fn verify_chain(events: &[StoredEvent<'_>]) -> Option<usize> {
    let mut prev = GENESIS.to_string();
    for (i, e) in events.iter().enumerate() {
        if e.prev_hash != prev {
            return Some(i);
        }
        let expect = chain_hash(&prev, e.event_type, e.payload_json, e.at_real_rfc3339);
        if e.hash != expect {
            return Some(i);
        }
        prev = expect;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_tampering() {
        let h1 = chain_hash(GENESIS, "REQUESTED", r#"{"amount":2000000}"#, "2026-11-24T10:00:00Z");
        let h2 = chain_hash(&h1, "REMINDED_1", "{}", "2026-11-25T10:00:00Z");
        let mut evs = vec![
            StoredEvent { event_type: "REQUESTED", payload_json: r#"{"amount":2000000}"#, at_real_rfc3339: "2026-11-24T10:00:00Z", prev_hash: GENESIS, hash: &h1 },
            StoredEvent { event_type: "REMINDED_1", payload_json: "{}", at_real_rfc3339: "2026-11-25T10:00:00Z", prev_hash: &h1, hash: &h2 },
        ];
        assert_eq!(verify_chain(&evs), None);
        evs[0].payload_json = r#"{"amount":20000000}"#;
        assert_eq!(verify_chain(&evs), Some(0));
    }
}
