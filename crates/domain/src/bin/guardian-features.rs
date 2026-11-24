//! CLI cho DA: đọc JSONL `{"draft": Draft, "history": [PastTransfer]}` từ stdin,
//! in JSONL `{"features": Features, "vector": [..], "signals": [..]}` ra stdout.
//!
//! Đặc trưng lúc huấn luyện và lúc chạy thật vì vậy dùng chung một đoạn code.
//!
//!     cargo run -q -p domain --bin guardian-features < data/out/labeled.jsonl > data/out/features.jsonl

use std::io::{self, BufRead, Write};

use domain::guardian::{compute, Draft, PastTransfer};
use serde::Deserialize;

#[derive(Deserialize)]
struct Input {
    draft: Draft,
    history: Vec<PastTransfer>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = io::stdin();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (i, line) in stdin.lock().lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let input: Input = serde_json::from_str(&line).map_err(|e| format!("dòng {}: {e}", i + 1))?;
        let f = compute(&input.draft, &input.history);
        let row = serde_json::json!({ "features": f, "vector": f.vector(), "signals": f.signals() });
        writeln!(out, "{row}")?;
    }
    out.flush()?;
    Ok(())
}
