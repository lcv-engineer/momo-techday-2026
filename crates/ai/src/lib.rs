//! AI gateway.
//!
//! Quy tắc:
//! - LLM chỉ trả JSON theo schema sinh từ struct Rust (`schemars`) và được parse lại bằng
//!   `serde` với `deny_unknown_fields`. Parse lỗi coi như timeout.
//! - Mọi route có timeout và **template dự phòng**: LLM hỏng thì demo vẫn chạy.
//! - LLM không có tool nào ghi dữ liệu. Không route nào chạm vào tiền.
//!
//! Route (xem tech spec §4): `guardian.explain` (đã có), `recovery.draft`,
//! `recovery.classify_reply`, `shield.assess`, `dossier.compose` (TODO theo lịch).

pub mod client;
pub mod guardian;
mod structured;

pub use client::{build_client_from_env, Effort, LlmClient, LlmError, LlmRequest};
pub use structured::{call_structured, Outcome};
