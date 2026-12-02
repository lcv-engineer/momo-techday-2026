use std::sync::Arc;

use ai::LlmClient;
use store::sqlx::PgPool;
use uuid::Uuid;

use crate::{
    rate_limit::{RateLimiter, LLM_LIMIT},
    receipts::Receipts,
    turnstile::Turnstile,
};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub llm: Arc<dyn LlmClient>,
    pub limiter: Arc<RateLimiter>,
    pub receipts: Arc<Receipts>,
    /// Agent Tra cứu điểm đến mới (Sonnet + web search); `None` khi tắt LLM.
    pub researcher: Option<Arc<ai::research::Researcher>>,
    pub turnstile: Arc<Turnstile>,
}

impl AppState {
    /// Client LLM cho một lượt của sandbox: quá hạn mức thì trả client luôn lỗi, route dùng câu mẫu (TS §5).
    pub async fn llm_for(&self, session_id: Uuid) -> Arc<dyn LlmClient> {
        if self.llm_allowed(session_id).await {
            self.llm.clone()
        } else {
            Arc::new(ai::OverQuota)
        }
    }

    /// Đếm một lần gọi LLM của sandbox (kể cả lần Lambda gọi thay); `false` khi đã quá hạn mức.
    pub async fn llm_allowed(&self, session_id: Uuid) -> bool {
        self.limiter.allow(&format!("llm#{session_id}"), LLM_LIMIT).await
    }

    /// Ghi một lần gọi LLM vào `llm_calls`; lỗi ghi chỉ được log, không làm hỏng route.
    pub async fn log_llm<T>(&self, session_id: Uuid, route: &str, client: &dyn LlmClient, out: &ai::Outcome<T>) {
        let call = store::LlmCall {
            session_id: Some(session_id),
            route,
            model: client.model(),
            latency_ms: out.latency_ms,
            fallback_used: out.fallback_used,
            error: out.error.as_deref(),
            input_tokens: out.usage.input_tokens,
            output_tokens: out.usage.output_tokens,
        };
        store::log_llm_call(&self.pool, call).await;
    }
}
