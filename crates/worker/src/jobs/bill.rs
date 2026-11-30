//! Bill (TS §7, §13): chép kết quả Lambda đọc bill từ DynamoDB về Postgres; hết hạn nhận món.

use std::time::Duration as StdDuration;

use anyhow::Context;
use aws_sdk_dynamodb::types::AttributeValue;
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;
use store::sqlx::PgConnection;

use super::{uuid_field, Deps, Job, Next};

/// Hỏi lại DynamoDB sau 5 giây (giờ sandbox) khi Lambda chưa ghi xong.
const POLL: StdDuration = StdDuration::from_secs(5);

/// `receipt_result`: Lambda ghi `receipt#<id>`; chưa có thì chờ tới `give_up_at` (giờ thật), quá thì nhập tay.
pub async fn result(conn: &mut PgConnection, job: &Job, deps: &Deps) -> anyhow::Result<Next> {
    let receipt_id = uuid_field(&job.payload, "receipt_id")?;
    let give_up: DateTime<Utc> = job
        .payload
        .get("give_up_at")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .context("payload thiếu give_up_at")?;
    let item = match &deps.results {
        Some((client, table)) => {
            let res = client
                .get_item()
                .table_name(table)
                .key("key", AttributeValue::S(format!("receipt#{receipt_id}")))
                .consistent_read(true)
                .send()
                .await;
            match res {
                Ok(out) => out.item,
                Err(e) => {
                    tracing::warn!(error = ?e, %receipt_id, "read receipt result failed");
                    None
                }
            }
        }
        None => None,
    };
    let Some(item) = item else {
        if Utc::now() < give_up && deps.results.is_some() {
            return Ok(Next::Later(job.now + Duration::from_std(POLL)?));
        }
        tracing::warn!(%receipt_id, "no receipt result from lambda, manual entry");
        store::apply_receipt(conn, receipt_id, None, job.now).await?;
        return Ok(Next::Done);
    };

    let s = |k: &str| item.get(k).and_then(|v| v.as_s().ok()).cloned();
    let n = |k: &str| item.get(k).and_then(|v| v.as_n().ok()).and_then(|v| v.parse::<i64>().ok());
    let fallback = item.get("fallback_used").and_then(|v| v.as_bool().ok()).copied().unwrap_or(true);
    let value: Option<Value> = if fallback { None } else { s("result").and_then(|r| serde_json::from_str(&r).ok()) };
    let model = s("model").unwrap_or_else(|| "lambda".into());
    let error = s("error");
    let call = store::LlmCall {
        session_id: Some(job.session_id),
        route: "receipt.extract",
        model: &model,
        latency_ms: n("latency_ms").unwrap_or(0).max(0) as u128,
        fallback_used: value.is_none(),
        error: error.as_deref(),
        input_tokens: n("input_tokens"),
        output_tokens: n("output_tokens"),
    };
    store::log_llm_call(&deps.pool, call).await;
    store::apply_receipt(conn, receipt_id, value.as_ref(), job.now).await?;
    Ok(Next::Done)
}

/// `claim_timeout`: 12 giờ sau khi bill có món chưa ai nhận → chia đều phần đó cho người có mặt.
pub async fn claim_timeout(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let expense_id = uuid_field(&job.payload, "expense_id")?;
    store::close_claims(conn, expense_id, job.now).await?;
    Ok(Next::Done)
}

/// `contest_window`: hết 24 giờ phản đối khoản ứng trên ngưỡng → đếm lần cuối (BL §7.6).
pub async fn contest_window(conn: &mut PgConnection, job: &Job) -> anyhow::Result<Next> {
    let expense_id = uuid_field(&job.payload, "expense_id")?;
    store::settle_contest(conn, expense_id, job.now).await?;
    Ok(Next::Done)
}
