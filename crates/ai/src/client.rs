use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use serde_json::{json, Value};

/// Model cố định: sau 03/12 không được sửa sản phẩm, nên không dùng alias.
pub const DEFAULT_MODEL: &str = "claude-haiku-5-5";
const ANTHROPIC_VERSION: &str = "2026-10-21";

/// `Low`: route cần nhanh (Router, Planner): effort low và tắt suy nghĩ (Claude Haiku 5.5 nhận
/// `thinking: disabled` ở effort `high` trở xuống). Đo 01/12: Router hết token suy nghĩ, ~3 giây.
/// `Medium`: route cần chính xác (đọc bill, hóa đơn): effort medium, để model tự suy nghĩ.
#[derive(Debug, Clone, Copy)]
pub enum Effort {
    Low,
    Medium,
}

impl Effort {
    fn as_str(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
        }
    }
}

/// Ảnh gửi kèm (đọc bill): bytes gốc, đã kiểm định dạng bằng magic bytes ở `api`.
#[derive(Debug, Clone)]
pub struct Image {
    pub media_type: String,
    pub data: Vec<u8>,
}

/// Một yêu cầu structured output.
#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub system: String,
    pub user: String,
    pub image: Option<Image>,
    /// JSON Schema của kết quả (sinh từ struct bằng `schemars`).
    pub schema: Value,
    pub max_tokens: u32,
    pub effort: Effort,
}

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("LLM đang tắt (LLM_PROVIDER=none)")]
    Disabled,
    #[error("vượt hạn mức gọi LLM của sandbox")]
    OverQuota,
    #[error("lỗi kết nối: {0}")]
    Transport(String),
    #[error("API trả lỗi {status}: {body}")]
    Api { status: u16, body: String },
    #[error("model từ chối trả lời")]
    Refusal,
    #[error("không có khối text trong phản hồi (stop_reason={0})")]
    NoText(String),
    #[error("JSON sai schema: {0}")]
    BadJson(String),
    #[error("quá thời gian")]
    Timeout,
}

/// Số token của một lần gọi (từ trường `usage` của Messages API), để tính chi phí LLM mỗi quỹ (TS §13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
}

/// Kết quả thô của một lần gọi: JSON của khối text đầu tiên và số token đã dùng.
#[derive(Debug, Clone)]
pub struct Completion {
    pub text: String,
    pub usage: Usage,
}

#[async_trait]
pub trait LlmClient: Send + Sync {
    /// Trả về JSON của khối text đầu tiên và số token. Lỗi thì không có token để ghi.
    async fn complete_json(&self, req: &LlmRequest) -> Result<Completion, LlmError>;
    fn model(&self) -> &str;
}

/// Body chung theo định dạng Messages API.
fn messages_body(req: &LlmRequest) -> Value {
    use base64::Engine;
    let content = match &req.image {
        None => json!(req.user),
        Some(img) => json!([
            { "type": "image", "source": { "type": "base64", "media_type": img.media_type,
              "data": base64::engine::general_purpose::STANDARD.encode(&img.data) } },
            { "type": "text", "text": req.user },
        ]),
    };
    let mut body = json!({
        "max_tokens": req.max_tokens,
        "system": req.system,
        "messages": [{ "role": "user", "content": content }],
        "output_config": {
            "effort": req.effort.as_str(),
            "format": { "type": "json_schema", "schema": req.schema },
        },
    });
    if matches!(req.effort, Effort::Low) {
        body["thinking"] = json!({ "type": "disabled" });
    }
    body
}

fn usage_of(resp: &Value) -> Usage {
    let field = |k: &str| resp.get("usage").and_then(|u| u.get(k)).and_then(Value::as_i64);
    Usage { input_tokens: field("input_tokens"), output_tokens: field("output_tokens") }
}

/// Đọc khối text và số token từ phản hồi Messages API.
fn completion(resp: &Value) -> Result<Completion, LlmError> {
    Ok(Completion { text: extract_text(resp)?, usage: usage_of(resp) })
}

/// Đọc khối text từ phản hồi Messages API. Kiểm tra `stop_reason` trước khi đọc nội dung.
fn extract_text(resp: &Value) -> Result<String, LlmError> {
    let stop = resp.get("stop_reason").and_then(Value::as_str).unwrap_or("");
    if stop == "refusal" {
        return Err(LlmError::Refusal);
    }
    resp.get("content")
        .and_then(Value::as_array)
        .and_then(|blocks| {
            blocks
                .iter()
                .find(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .and_then(|b| b.get("text").and_then(Value::as_str))
        })
        .map(str::to_owned)
        .ok_or_else(|| LlmError::NoText(stop.to_owned()))
}

/// Gọi thẳng Claude API bằng HTTP (Anthropic không có SDK Rust chính thức).
pub struct AnthropicHttp {
    http: reqwest::Client,
    api_key: String,
    base_url: String,
    model: String,
}

impl AnthropicHttp {
    pub fn new(api_key: String, model: String) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().expect("reqwest client");
        Self { http, api_key, base_url: "https://api.anthropic.com".into(), model }
    }
}

#[async_trait]
impl LlmClient for AnthropicHttp {
    async fn complete_json(&self, req: &LlmRequest) -> Result<Completion, LlmError> {
        let mut body = messages_body(req);
        body["model"] = Value::String(self.model.clone());
        let resp = self
            .http
            .post(format!("{}/v1/messages", self.base_url))
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Transport(e.to_string()))?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| LlmError::Transport(e.to_string()))?;
        if !status.is_success() {
            return Err(LlmError::Api { status: status.as_u16(), body: text });
        }
        let v: Value = serde_json::from_str(&text).map_err(|e| LlmError::BadJson(e.to_string()))?;
        completion(&v)
    }

    fn model(&self) -> &str {
        &self.model
    }
}

/// Claude qua Amazon Bedrock (`InvokeModel`). Xác thực bằng IAM role của task ECS.
///
/// TODO: gửi thử một request thật để chốt hai điểm trên Bedrock:
/// trường `anthropic_version` và việc `output_config.format` được chấp nhận.
#[cfg(feature = "bedrock")]
pub struct Bedrock {
    client: aws_sdk_bedrockruntime::Client,
    model: String,
}

#[cfg(feature = "bedrock")]
impl Bedrock {
    pub async fn from_env(model: String) -> Self {
        let cfg = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
        Self { client: aws_sdk_bedrockruntime::Client::new(&cfg), model }
    }
}

#[cfg(feature = "bedrock")]
#[async_trait]
impl LlmClient for Bedrock {
    async fn complete_json(&self, req: &LlmRequest) -> Result<Completion, LlmError> {
        use aws_sdk_bedrockruntime::primitives::Blob;
        let mut body = messages_body(req);
        body["anthropic_version"] = Value::String("bedrock-2023-05-31".into());
        let bytes = serde_json::to_vec(&body).map_err(|e| LlmError::BadJson(e.to_string()))?;
        let out = self
            .client
            .invoke_model()
            .model_id(&self.model)
            .content_type("application/json")
            .accept("application/json")
            .body(Blob::new(bytes))
            .send()
            .await
            .map_err(|e| LlmError::Transport(format!("{e:?}")))?;
        let v: Value = serde_json::from_slice(out.body().as_ref()).map_err(|e| LlmError::BadJson(e.to_string()))?;
        completion(&v)
    }

    fn model(&self) -> &str {
        &self.model
    }
}

/// Client luôn lỗi: dùng khi chạy local không có key. Mọi route rơi về template.
pub struct Disabled;

#[async_trait]
impl LlmClient for Disabled {
    async fn complete_json(&self, _req: &LlmRequest) -> Result<Completion, LlmError> {
        Err(LlmError::Disabled)
    }
    fn model(&self) -> &str {
        "none"
    }
}

/// Client dùng khi sandbox đã gọi LLM quá hạn mức (TS §5): mọi route rơi về câu mẫu.
pub struct OverQuota;

#[async_trait]
impl LlmClient for OverQuota {
    async fn complete_json(&self, _req: &LlmRequest) -> Result<Completion, LlmError> {
        Err(LlmError::OverQuota)
    }
    fn model(&self) -> &str {
        "over-quota"
    }
}

/// `LLM_PROVIDER` = `anthropic` | `bedrock` | `none` (mặc định).
/// `LLM_MODEL` mặc định [`DEFAULT_MODEL`]; với Bedrock là model ID theo định dạng Bedrock.
pub async fn build_client_from_env() -> Arc<dyn LlmClient> {
    let provider = std::env::var("LLM_PROVIDER").unwrap_or_else(|_| "none".into());
    let model = std::env::var("LLM_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into());
    match provider.as_str() {
        "anthropic" => match std::env::var("ANTHROPIC_API_KEY") {
            Ok(key) => Arc::new(AnthropicHttp::new(key, model)),
            Err(_) => {
                tracing::warn!("LLM_PROVIDER=anthropic nhưng thiếu ANTHROPIC_API_KEY, dùng template");
                Arc::new(Disabled)
            }
        },
        #[cfg(feature = "bedrock")]
        "bedrock" => Arc::new(Bedrock::from_env(model).await),
        other => {
            if other != "none" {
                tracing::warn!(provider = other, "LLM_PROVIDER không hỗ trợ, dùng template");
            }
            Arc::new(Disabled)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_is_checked_before_content() {
        let v = json!({"stop_reason": "refusal", "content": [{"type": "text", "text": "{}"}]});
        assert!(matches!(extract_text(&v), Err(LlmError::Refusal)));
    }

    #[test]
    fn skips_thinking_blocks() {
        let v = json!({"stop_reason": "end_turn", "content": [
            {"type": "thinking", "thinking": ""},
            {"type": "text", "text": "{\"a\":1}"}
        ]});
        assert_eq!(extract_text(&v).unwrap(), "{\"a\":1}");
    }
}

#[cfg(test)]
mod usage_tests {
    use super::*;

    #[test]
    fn reads_text_and_usage() {
        let v = json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": "{}" }],
                        "usage": { "input_tokens": 120, "output_tokens": 30 } });
        let c = completion(&v).unwrap();
        assert_eq!(c.text, "{}");
        assert_eq!(c.usage, Usage { input_tokens: Some(120), output_tokens: Some(30) });
    }

    #[test]
    fn image_goes_before_text_as_base64() {
        let req = LlmRequest {
            system: String::new(),
            user: "đọc".into(),
            image: Some(Image { media_type: "image/png".into(), data: vec![1, 2, 3] }),
            schema: json!({}),
            max_tokens: 10,
            effort: Effort::Low,
        };
        let content = &messages_body(&req)["messages"][0]["content"];
        assert_eq!(content[0]["source"]["data"], "AQID");
        assert_eq!(content[0]["source"]["media_type"], "image/png");
        assert_eq!(content[1]["text"], "đọc");
    }
}
