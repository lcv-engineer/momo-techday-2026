//! Ảnh hóa đơn và đọc bill (TS §13).
//!
//! - Đặt `RECEIPTS_BUCKET`: ảnh lên S3 (`receipts/<receipt_id>`). Đặt thêm `RECEIPT_LAMBDA`: đọc bill bất đồng bộ
//!   bằng Lambda (`InvocationType=Event`), Lambda ghi kết quả vào DynamoDB, worker chép về Postgres.
//! - Không đặt: ảnh lưu `receipts.bytes`, `api` gọi `receipt.extract` trực tiếp (chạy nền, không chặn request).

use aws_sdk_lambda::{primitives::Blob, types::InvocationType};
use aws_sdk_s3::primitives::ByteStream;
use serde_json::json;
use uuid::Uuid;

pub struct Receipts {
    s3: Option<(aws_sdk_s3::Client, String)>,
    lambda: Option<(aws_sdk_lambda::Client, String)>,
}

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Receipts {
    pub async fn from_env() -> Self {
        let bucket = env("RECEIPTS_BUCKET");
        let function = env("RECEIPT_LAMBDA");
        let Some(bucket) = bucket else {
            if function.is_some() {
                tracing::warn!("RECEIPT_LAMBDA cần RECEIPTS_BUCKET (Lambda đọc ảnh từ S3): đọc bill trực tiếp");
            }
            tracing::info!("RECEIPTS_BUCKET trống: ảnh lưu Postgres, đọc bill trực tiếp");
            return Self { s3: None, lambda: None };
        };
        let cfg = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
        Self {
            s3: Some((aws_sdk_s3::Client::new(&cfg), bucket)),
            lambda: function.map(|f| (aws_sdk_lambda::Client::new(&cfg), f)),
        }
    }

    pub fn uses_s3(&self) -> bool {
        self.s3.is_some()
    }

    pub fn uses_lambda(&self) -> bool {
        self.lambda.is_some()
    }

    pub async fn put(&self, key: &str, mime: &str, bytes: Vec<u8>) -> Result<(), String> {
        let Some((client, bucket)) = &self.s3 else { return Err("chưa cấu hình S3".into()) };
        client
            .put_object()
            .bucket(bucket)
            .key(key)
            .content_type(mime)
            .body(ByteStream::from(bytes))
            .send()
            .await
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        let Some((client, bucket)) = &self.s3 else { return Err("chưa cấu hình S3".into()) };
        let out = client.get_object().bucket(bucket).key(key).send().await.map_err(|e| format!("{e:?}"))?;
        let body = out.body.collect().await.map_err(|e| format!("{e:?}"))?;
        Ok(body.into_bytes().to_vec())
    }

    /// Gọi Lambda đọc bill, không chờ kết quả.
    pub async fn invoke(&self, receipt_id: Uuid, key: &str, mime: &str) -> Result<(), String> {
        let (Some((client, function)), Some((_, bucket))) = (&self.lambda, &self.s3) else {
            return Err("chưa cấu hình Lambda".into());
        };
        let event = json!({ "receipt_id": receipt_id, "bucket": bucket, "key": key, "mime": mime });
        client
            .invoke()
            .function_name(function)
            .invocation_type(InvocationType::Event)
            .payload(Blob::new(event.to_string()))
            .send()
            .await
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    }
}

/// Định dạng ảnh theo magic bytes (TS §11), không tin content-type của client.
pub fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_only_three_formats() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"GIF89a"), None);
        assert_eq!(sniff(b"<svg"), None);
        assert_eq!(sniff(b"RIFF"), None);
    }
}
