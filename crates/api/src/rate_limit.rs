//! Đếm tần suất bằng DynamoDB (TS §13): mỗi khóa một dòng `<khóa>#<cửa sổ>`, cột `n` tăng bằng `UpdateItem ADD`,
//! cột `ttl` để DynamoDB tự xóa dòng cũ.
//!
//! Không đặt `RATE_LIMIT_TABLE` thì không đếm (chạy local, TS §13). Lỗi DynamoDB thì cho qua và ghi log:
//! đây là lớp chống spam, không phải chỗ giữ tiền, nên không để nó làm hỏng luồng góp tiền.

use aws_sdk_dynamodb::types::{AttributeValue, ReturnValue};
use chrono::Utc;

/// `/pay/:code`: tối đa 30 request mỗi phút mỗi mã (TS §6).
pub const PAY_LIMIT: (i64, i64) = (30, 60);
/// Gọi LLM: tối đa 200 lần mỗi sandbox mỗi giờ (TS §5).
pub const LLM_LIMIT: (i64, i64) = (200, 3600);

pub struct RateLimiter {
    dynamo: Option<(aws_sdk_dynamodb::Client, String)>,
}

impl RateLimiter {
    pub async fn from_env() -> Self {
        let table = std::env::var("RATE_LIMIT_TABLE").unwrap_or_default();
        if table.trim().is_empty() {
            tracing::info!("RATE_LIMIT_TABLE trống: không đếm tần suất");
            return Self { dynamo: None };
        }
        let cfg = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
        Self { dynamo: Some((aws_sdk_dynamodb::Client::new(&cfg), table)) }
    }

    /// Đếm một lượt cho `key`; `false` khi đã quá `limit` lượt trong cửa sổ `window_s` giây hiện tại.
    pub async fn allow(&self, key: &str, (limit, window_s): (i64, i64)) -> bool {
        let Some((client, table)) = &self.dynamo else { return true };
        let (item_key, ttl) = window_key(key, Utc::now().timestamp(), window_s);
        let res = client
            .update_item()
            .table_name(table)
            .key("key", AttributeValue::S(item_key))
            // `ttl` là từ khóa của DynamoDB nên phải đặt tên thay thế.
            .update_expression("ADD n :one SET #ttl = if_not_exists(#ttl, :ttl)")
            .expression_attribute_names("#ttl", "ttl")
            .expression_attribute_values(":one", AttributeValue::N("1".into()))
            .expression_attribute_values(":ttl", AttributeValue::N(ttl.to_string()))
            .return_values(ReturnValue::UpdatedNew)
            .send()
            .await;
        match res {
            Ok(out) => {
                let n =
                    out.attributes().and_then(|a| a.get("n")).and_then(|v| v.as_n().ok()).and_then(|n| n.parse().ok());
                n.is_none_or(|n: i64| n <= limit)
            }
            Err(e) => {
                tracing::warn!(error = ?e, key, "rate limit check failed, allowing");
                true
            }
        }
    }
}

/// Khóa của cửa sổ chứa `now` và thời điểm hết hạn (hết cửa sổ kế tiếp, để không xóa sớm).
fn window_key(key: &str, now: i64, window_s: i64) -> (String, i64) {
    let window = now / window_s;
    (format!("{key}#{window}"), (window + 2) * window_s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_window_same_key_and_ttl_after_window() {
        let (a, ttl) = window_key("pay#X", 120, 60);
        let (b, _) = window_key("pay#X", 179, 60);
        let (c, _) = window_key("pay#X", 180, 60);
        assert_eq!(a, "pay#X#2");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(ttl, 240);
    }
}
