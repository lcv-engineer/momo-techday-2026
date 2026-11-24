use std::{sync::Arc, time::Duration};

use ai::LlmClient;
use domain::guardian::Weights;
use store::sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub llm: Arc<dyn LlmClient>,
    pub weights: Arc<Weights>,
    pub guardian_timeout: Duration,
}

/// Đọc trọng số Hộ Vệ từ `GUARDIAN_WEIGHTS` (đường dẫn file JSON); thiếu thì dùng mặc định.
pub fn load_weights() -> Weights {
    match std::env::var("GUARDIAN_WEIGHTS") {
        Ok(path) => match std::fs::read_to_string(&path).map(|s| serde_json::from_str::<Weights>(&s)) {
            Ok(Ok(w)) => w,
            Ok(Err(e)) => {
                tracing::warn!(%path, error = %e, "guardian weights JSON sai định dạng, dùng mặc định");
                Weights::default()
            }
            Err(e) => {
                tracing::warn!(%path, error = %e, "không đọc được guardian weights, dùng mặc định");
                Weights::default()
            }
        },
        Err(_) => Weights::default(),
    }
}
