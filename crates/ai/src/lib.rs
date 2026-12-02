//! AI gateway.
//!
//! Quy tắc:
//! - LLM chỉ trả JSON theo schema sinh từ struct Rust (`schemars`) và được parse lại bằng
//!   `serde` với `deny_unknown_fields`. Parse lỗi coi như timeout.
//! - Mọi route có timeout và **template dự phòng**: LLM hỏng thì demo vẫn chạy.
//! - LLM không có tool nào ghi dữ liệu. Không route nào chạm vào tiền.

pub mod bill;
pub mod client;
pub mod narrate;
pub mod plan_edit;
pub mod planner;
pub mod receipt;
pub mod reconcile;
pub mod research;
pub mod router;
mod structured;

pub use client::{build_client_from_env, Completion, Effort, Image, LlmClient, LlmError, LlmRequest, OverQuota, Usage};
pub use structured::{call_structured, Outcome};
