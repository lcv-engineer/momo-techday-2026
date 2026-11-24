//! Lõi nghiệp vụ, không có IO (không DB, không mạng, không đồng hồ hệ thống).
//!
//! Mọi bất biến về tiền nằm ở đây để test được bằng `cargo test` và `proptest`:
//! - [`money::Amount`] luôn dương, tính bằng đồng, không dùng float.
//! - [`ledger::transfer_postings`] luôn có tổng delta = 0.
//! - [`refund::accept`] không nhận tham số đích hay số tiền: hoàn trả luôn về đúng
//!   tài khoản gốc, đúng số tiền gốc.

pub mod evidence;
pub mod guardian;
pub mod ledger;
pub mod money;
pub mod refund;

pub use money::Amount;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Định danh tài khoản (ví hoặc tài khoản ngân hàng mô phỏng).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(pub Uuid);

/// Định danh người dùng trong một sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserId(pub Uuid);
