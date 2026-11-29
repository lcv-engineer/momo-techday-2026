//! Ghi lại mỗi lần gọi LLM (bảng `llm_calls`) để đo độ trễ, tỷ lệ dùng câu mẫu và chi phí.

use sqlx::PgPool;
use uuid::Uuid;

pub struct LlmCall<'a> {
    pub session_id: Option<Uuid>,
    pub route: &'a str,
    pub model: &'a str,
    pub latency_ms: u128,
    pub fallback_used: bool,
    pub error: Option<&'a str>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
}

/// Ghi thất bại chỉ in lỗi, không làm hỏng route.
pub async fn log_llm_call(pool: &PgPool, c: LlmCall<'_>) {
    let res = sqlx::query(
        "INSERT INTO llm_calls (session_id, route, model, latency_ms, fallback_used, error, input_tokens, output_tokens)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(c.session_id)
    .bind(c.route)
    .bind(c.model)
    .bind(c.latency_ms.min(i32::MAX as u128) as i32)
    .bind(c.fallback_used)
    .bind(c.error)
    .bind(c.input_tokens.map(|t| t.min(i64::from(i32::MAX)) as i32))
    .bind(c.output_tokens.map(|t| t.min(i64::from(i32::MAX)) as i32))
    .execute(pool)
    .await;
    if let Err(e) = res {
        eprintln!("log_llm_call failed: {e}");
    }
}
