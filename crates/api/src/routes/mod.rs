pub mod refunds;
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
        .route("/transfers/precheck", post(transfers::precheck))
        .route("/transfers", post(transfers::create))
        .route("/refund-cases", post(refunds::create))
        .route("/refund-cases/{id}", get(refunds::get))
        .route("/refund-cases/{id}/accept", post(refunds::accept))
        .route("/refund-cases/{id}/decline", post(refunds::decline))
        // TODO theo lịch: /sandbox/reset, /sandbox/scenario/{name}, /messages, /shield/alerts,
        // /refund-cases/{id}/dossier, /ops/cases, /scoreboard
        .with_state(state)
}

/// Health check cho ALB/ECS: kiểm tra cả kết nối DB.
async fn healthz(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let (one,): (i32,) = store::sqlx::query_as("SELECT 1").fetch_one(&state.pool).await?;
    Ok(Json(json!({ "ok": one == 1, "model": state.llm.model() })))
}
