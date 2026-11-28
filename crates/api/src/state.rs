use std::sync::Arc;

use ai::LlmClient;
use store::sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub llm: Arc<dyn LlmClient>,
}
