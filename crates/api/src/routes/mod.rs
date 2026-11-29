mod access;
pub mod agent;
pub mod funds;
pub mod obligations;
pub mod pay;
pub mod payments;
pub mod proposals;
pub mod purchases;
pub mod sandbox;
pub mod transfers;
pub mod trips;
pub mod votes;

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
        .route("/proposals", post(proposals::create))
        .route("/proposals/{id}/confirm", post(proposals::confirm))
        .route("/proposals/{id}/cancel", post(proposals::cancel))
        .route("/funds", get(funds::list))
        .route("/funds/{id}", get(funds::get))
        .route("/funds/{id}/feed", get(funds::feed))
        .route("/funds/{id}/cash", post(payments::record_cash))
        .route("/payments/{id}/cash-confirm", post(payments::cash_confirm))
        .route("/payments/{id}/assign", post(payments::assign))
        .route("/sim/bank-transfer", post(payments::sim_bank_transfer))
        .route("/votes/{id}/ballot", post(votes::ballot))
        .route("/agent/message", post(agent::message))
        .route("/trips", post(trips::create))
        .route("/trips/{id}/plan", get(trips::get_plan))
        .route("/funds/{id}/pact/accept", post(trips::accept_pact))
        .route("/obligations/{id}/pay", post(funds::pay_obligation))
        .route("/obligations/{id}/need-time", post(obligations::need_time))
        .route("/plan-items/{id}/purchase", post(purchases::purchase))
        .route("/pay/{code}", get(pay::show).post(pay::submit))
        .with_state(state)
}

/// Health check cho ALB/ECS: kiểm tra cả kết nối DB.
async fn healthz(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let (one,): (i32,) = store::sqlx::query_as("SELECT 1").fetch_one(&state.pool).await?;
    Ok(Json(json!({ "ok": one == 1, "model": state.llm.model() })))
}
