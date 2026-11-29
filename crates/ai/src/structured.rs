use std::time::{Duration, Instant};

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::client::{Effort, LlmClient, LlmError, LlmRequest, Usage};

/// Kết quả một lần gọi route, kèm thông tin để ghi vào bảng `llm_calls`.
#[derive(Debug)]
pub struct Outcome<T> {
    pub value: T,
    pub fallback_used: bool,
    pub latency_ms: u128,
    pub error: Option<String>,
    /// Token đã dùng: có cả khi JSON trả về sai khuôn (đã tốn tiền), không có khi lỗi kết nối hay timeout.
    pub usage: Usage,
}

/// Sinh JSON Schema từ struct và bỏ các khoá meta không cần cho structured output.
pub(crate) fn schema_of<T: JsonSchema>() -> Value {
    let mut v = serde_json::to_value(schemars::schema_for!(T)).expect("schema serializes");
    if let Some(obj) = v.as_object_mut() {
        obj.remove("$schema");
        obj.remove("title");
    }
    v
}

/// Gọi LLM với structured output; lỗi, timeout hay JSON sai schema đều trả về `fallback`.
pub async fn call_structured<T>(
    client: &dyn LlmClient,
    system: &str,
    user: String,
    max_tokens: u32,
    effort: Effort,
    timeout: Duration,
    fallback: impl FnOnce() -> T,
) -> Outcome<T>
where
    T: DeserializeOwned + JsonSchema,
{
    let req = LlmRequest { system: system.to_owned(), user, schema: schema_of::<T>(), max_tokens, effort };
    let started = Instant::now();
    let mut usage = Usage::default();
    let result = match tokio::time::timeout(timeout, client.complete_json(&req)).await {
        Err(_) => Err(LlmError::Timeout),
        Ok(Err(e)) => Err(e),
        Ok(Ok(c)) => {
            usage = c.usage;
            serde_json::from_str::<T>(&c.text).map_err(|e| LlmError::BadJson(e.to_string()))
        }
    };
    let latency_ms = started.elapsed().as_millis();
    match result {
        Ok(value) => Outcome { value, fallback_used: false, latency_ms, error: None, usage },
        Err(e) => {
            tracing::warn!(error = %e, model = client.model(), "LLM route fell back to template");
            Outcome { value: fallback(), fallback_used: true, latency_ms, error: Some(e.to_string()), usage }
        }
    }
}
