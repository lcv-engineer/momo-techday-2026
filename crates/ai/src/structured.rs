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
    sanitize(&mut v);
    v
}

/// Structured output không nhận ràng buộc số/chuỗi (vd. `minimum` schemars sinh cho số không âm) và
/// đòi `additionalProperties: false` ở mọi object. Bỏ ràng buộc ở đây; serde vẫn kiểm kiểu khi parse.
fn sanitize(v: &mut Value) {
    match v {
        Value::Object(obj) => {
            for k in
                ["minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "multipleOf", "minLength", "maxLength"]
            {
                obj.remove(k);
            }
            // `format` chỉ hợp lệ cho chuỗi (date, uuid…); schemars gắn `uint32`, `double`… cho số.
            let numeric = |t: &Value| matches!(t.as_str(), Some("integer" | "number"));
            let is_number = match obj.get("type") {
                Some(Value::Array(ts)) => ts.iter().any(numeric), // Option<u64> → ["integer", "null"]
                Some(t) => numeric(t),
                None => false,
            };
            if is_number {
                obj.remove("format");
            }
            // Mọi trường đều phải có mặt (trường `Option` vẫn được `null`). Không bắt buộc thì model bỏ hẳn các trường
            // tuỳ chọn và serde coi là `None`: router từng trả mọi tham số rỗng dù câu đã nói đủ (đo 30/11).
            if let Some(keys) =
                obj.get("properties").and_then(Value::as_object).map(|p| p.keys().cloned().collect::<Vec<_>>())
            {
                obj.insert("additionalProperties".into(), Value::Bool(false));
                obj.insert("required".into(), Value::Array(keys.into_iter().map(Value::String).collect()));
            }
            // Enum có doc comment từng biến thể thành `oneOf` các `const`; API trả 400 (`bill.exception`, đo 30/11).
            let consts: Option<Vec<Value>> = match obj.get("oneOf") {
                Some(Value::Array(vs)) => {
                    vs.iter().map(|x| x.get("const").filter(|c| c.is_string()).cloned()).collect()
                }
                _ => None,
            };
            if let Some(consts) = consts {
                obj.remove("oneOf");
                obj.insert("type".into(), Value::String("string".into()));
                obj.insert("enum".into(), Value::Array(consts));
            }
            obj.values_mut().for_each(sanitize);
        }
        Value::Array(items) => items.iter_mut().for_each(sanitize),
        _ => {}
    }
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
    let req = LlmRequest { system: system.to_owned(), user, image: None, schema: schema_of::<T>(), max_tokens, effort };
    run(client, req, timeout, fallback).await
}

/// Chạy một yêu cầu đã dựng sẵn (dùng khi gửi kèm ảnh); `req.schema` phải là `schema_of::<T>()`.
pub(crate) async fn run<T>(
    client: &dyn LlmClient,
    req: LlmRequest,
    timeout: Duration,
    fallback: impl FnOnce() -> T,
) -> Outcome<T>
where
    T: DeserializeOwned + JsonSchema,
{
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_property_is_required_but_option_stays_nullable() {
        let schema = schema_of::<crate::router::Route>();
        let required: Vec<&str> = schema["required"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert!(
            required.contains(&"destination") && required.contains(&"budget_scope") && required.contains(&"intent")
        );
        assert_eq!(schema["properties"]["destination"]["type"], serde_json::json!(["string", "null"]));
    }

    #[test]
    fn documented_enum_has_no_one_of() {
        let s = schema_of::<crate::bill::Exception>().to_string();
        assert!(!s.contains("oneOf"), "còn oneOf: {s}");
        assert!(s.contains(r#""enum":["exclude_items","exclude_expense","claim_items"]"#), "{s}");
    }

    #[derive(JsonSchema)]
    #[allow(dead_code)]
    struct Sample {
        people: u32,
        budget: Option<u64>,
        note: String,
        items: Vec<Inner>,
    }

    #[derive(JsonSchema)]
    #[allow(dead_code)]
    struct Inner {
        qty: u8,
    }

    #[test]
    fn schema_has_no_unsupported_keywords() {
        let s = schema_of::<Sample>().to_string();
        for bad in ["\"minimum\"", "\"maximum\"", "\"uint32\"", "\"uint64\"", "\"uint8\""] {
            assert!(!s.contains(bad), "{bad} còn trong schema: {s}");
        }
        let v = schema_of::<Sample>();
        assert_eq!(v["additionalProperties"], Value::Bool(false));
    }
}
