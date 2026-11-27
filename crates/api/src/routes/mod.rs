pub mod sandbox;
pub mod transfers;

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};

use crate::{error::ApiResult, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/sandbox", post(sandbox::create))
        .route("/sandbox/clock", post(sandbox::advance_clock))
        .route("/me", get(sandbox::me))
        .route("/transfers", post(transfers::create))
        .with_state(state)
}

/// Health check cho ALB/ECS: kiểm tra cả kết nối DB.
async fn healthz(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let (one,): (i32,) = store::sqlx::query_as("SELECT 1").fetch_one(&state.pool).await?;
    Ok(Json(json!({ "ok": one == 1, "model": state.llm.model() })))
}
