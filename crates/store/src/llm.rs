//! Ghi lại mỗi lần gọi LLM (bảng `llm_calls`) để đo độ trễ, tỷ lệ dùng câu mẫu và chi phí.

use sqlx::PgPool;
use uuid::Uuid;

pub async fn log_llm_call(
    pool: &PgPool,
    session_id: Option<Uuid>,
    route: &str,
    model: &str,
    latency_ms: u128,
    fallback_used: bool,
    error: Option<&str>,
) {
    let res = sqlx::query(
        "INSERT INTO llm_calls (session_id, route, model, latency_ms, fallback_used, error)
         VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(session_id)
    .bind(route)
    .bind(model)
    .bind(latency_ms.min(i32::MAX as u128) as i32)
    .bind(fallback_used)
    .bind(error)
    .execute(pool)
    .await;
    if let Err(e) = res {
        eprintln!("log_llm_call failed: {e}");
    }
}
