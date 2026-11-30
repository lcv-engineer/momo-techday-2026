//! Lambda đọc bill (TS §13). `api` gọi bất đồng bộ (`InvocationType=Event`) với `{receipt_id, bucket, key, mime}`.
//!
//! Đọc ảnh từ S3, gọi `receipt.extract` (crate `ai`: cùng prompt, schema, kiểm khuôn), rồi ghi `receipt#<id>` vào
//! DynamoDB (có `ttl`); worker chép về Postgres. Lambda không vào VPC, không cần mật khẩu DB.
//! Lỗi nào cũng ghi một dòng `fallback_used = true` để worker chuyển sang nhập tay ngay, không phải chờ hết hạn.
//!
//! Env: `RECEIPTS_BUCKET`, `TABLE` (bảng DynamoDB), `SECRET_ID` (mặc định `thuquy/prod`, đọc `ANTHROPIC_API_KEY`),
//! `LLM_MODEL` (mặc định như `ai`).

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use ai::{client::AnthropicHttp, receipt, Image, LlmClient};
use aws_sdk_dynamodb::types::AttributeValue;
use lambda_runtime::{service_fn, Error, LambdaEvent};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

const MAX_IMAGE: usize = 2 * 1024 * 1024;
/// Kết quả giữ 1 ngày trong DynamoDB; worker chép về trong vòng 1 phút.
const TTL_SECS: u64 = 24 * 3600;

struct App {
    s3: aws_sdk_s3::Client,
    dynamo: aws_sdk_dynamodb::Client,
    bucket: String,
    table: String,
    llm: Arc<dyn LlmClient>,
}

#[derive(Deserialize)]
struct Event {
    receipt_id: Uuid,
    bucket: String,
    key: String,
    mime: String,
}

fn env(key: &str) -> Result<String, Error> {
    std::env::var(key).map_err(|_| format!("thiếu biến môi trường {key}").into())
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt().json().without_time().init();
    let cfg = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
    let secret_id = std::env::var("SECRET_ID").unwrap_or_else(|_| "thuquy/prod".into());
    let secret = aws_sdk_secretsmanager::Client::new(&cfg).get_secret_value().secret_id(&secret_id).send().await?;
    let key = secret
        .secret_string()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .and_then(|v| v.get("ANTHROPIC_API_KEY").and_then(Value::as_str).map(str::to_owned))
        .filter(|k| !k.is_empty());
    let model = std::env::var("LLM_MODEL").unwrap_or_else(|_| ai::client::DEFAULT_MODEL.into());
    let llm: Arc<dyn LlmClient> = match key {
        Some(k) => Arc::new(AnthropicHttp::new(k, model)),
        None => {
            tracing::warn!("secret không có ANTHROPIC_API_KEY: mọi bill chuyển sang nhập tay");
            Arc::new(ai::client::Disabled)
        }
    };
    let app = Arc::new(App {
        s3: aws_sdk_s3::Client::new(&cfg),
        dynamo: aws_sdk_dynamodb::Client::new(&cfg),
        bucket: env("RECEIPTS_BUCKET")?,
        table: env("TABLE")?,
        llm,
    });
    lambda_runtime::run(service_fn(move |ev: LambdaEvent<Value>| {
        let app = app.clone();
        async move { handle(&app, ev.payload).await }
    }))
    .await
}

async fn handle(app: &App, payload: Value) -> Result<(), Error> {
    let e: Event = serde_json::from_value(payload)?;
    // Chỉ đọc đúng ảnh `api` đã tải lên: bucket đã cấu hình, khóa receipts/<receipt_id>, ba định dạng ảnh.
    let allowed = e.bucket == app.bucket
        && e.key == format!("receipts/{}", e.receipt_id)
        && matches!(e.mime.as_str(), "image/jpeg" | "image/png" | "image/webp");
    if !allowed {
        return save(app, e.receipt_id, None, Some("sự kiện không hợp lệ")).await;
    }
    let bytes = match app.s3.get_object().bucket(&e.bucket).key(&e.key).send().await {
        Ok(o) => match o.body.collect().await {
            Ok(b) => b.into_bytes().to_vec(),
            Err(err) => return save(app, e.receipt_id, None, Some(&format!("đọc ảnh lỗi: {err}"))).await,
        },
        Err(err) => return save(app, e.receipt_id, None, Some(&format!("đọc ảnh lỗi: {err:?}"))).await,
    };
    if bytes.len() > MAX_IMAGE {
        return save(app, e.receipt_id, None, Some("ảnh quá 2 MB")).await;
    }
    let out = receipt::extract(app.llm.as_ref(), Image { media_type: e.mime, data: bytes }).await;
    save(app, e.receipt_id, Some(&out), None).await
}

/// Ghi `receipt#<id>`: khuôn worker đọc ở `crates/worker/src/jobs/bill.rs`.
async fn save(
    app: &App,
    receipt_id: Uuid,
    out: Option<&ai::Outcome<receipt::Receipt>>,
    error: Option<&str>,
) -> Result<(), Error> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let n = |v: i64| AttributeValue::N(v.to_string());
    let mut req = app
        .dynamo
        .put_item()
        .table_name(&app.table)
        .item("key", AttributeValue::S(format!("receipt#{receipt_id}")))
        .item("ttl", AttributeValue::N((now + TTL_SECS).to_string()))
        .item("model", AttributeValue::S(app.llm.model().to_owned()));
    let fallback = out.is_none_or(|o| o.fallback_used);
    req = req.item("fallback_used", AttributeValue::Bool(fallback));
    if let Some(o) = out {
        req = req.item("latency_ms", n(o.latency_ms.min(i64::MAX as u128) as i64));
        if !o.fallback_used {
            req = req.item("result", AttributeValue::S(serde_json::to_string(&o.value)?));
        }
        if let Some(t) = o.usage.input_tokens {
            req = req.item("input_tokens", n(t));
        }
        if let Some(t) = o.usage.output_tokens {
            req = req.item("output_tokens", n(t));
        }
    }
    if let Some(err) = error.or(out.and_then(|o| o.error.as_deref())) {
        tracing::warn!(%receipt_id, error = err, "receipt fallback");
        req = req.item("error", AttributeValue::S(err.chars().take(500).collect()));
    }
    req.send().await?;
    Ok(())
}
