mod access;
pub mod agent;
pub mod expenses;
pub mod funds;
pub mod group;
pub mod leave;
pub mod obligations;
pub mod pay;
pub mod payments;
pub mod plan_edit;
pub mod proposals;
pub mod purchases;
pub mod research;
pub mod sandbox;
pub mod settlement;
pub mod swipe;
pub mod tickets;
pub mod transfers;
pub mod trips;
pub mod votes;

use axum::{
    extract::{DefaultBodyLimit, State},
    routing::{get, post, put},
    Json, Router,
};
use serde_json::{json, Value};

use crate::{error::ApiResult, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/destinations/research", get(research::status))
        .route("/sandbox", post(sandbox::create))
        .route("/sandbox/clock", post(sandbox::advance_clock))
        .route("/sandbox/incident", post(tickets::incident))
        .route("/funds/{id}/tickets", get(tickets::mine))
        .route("/me", get(sandbox::me))
        .route("/group", get(group::get))
        .route("/group/members", post(group::add))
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
        .route("/messages/{id}/approve", post(funds::approve_message))
        .route("/agent/message", post(agent::message))
        .route("/trips", post(trips::create))
        .route("/trips/options", get(trips::options))
        .route("/trips/{id}/plan", get(trips::get_plan))
        .route("/trips/{id}/plan/edit", post(plan_edit::edit_text))
        .route("/trips/{id}/plan/transport", post(plan_edit::transport))
        .route("/trips/{id}/plan/sight", post(plan_edit::sight))
        .route("/trips/{id}/plan/sight-options", post(plan_edit::sight_options))
        .route("/funds/{id}/pact/accept", post(trips::accept_pact))
        .route("/funds/{id}/leave", post(leave::request))
        .route("/obligations/{id}/pay", post(funds::pay_obligation))
        .route("/obligations/{id}/need-time", post(obligations::need_time))
        .route("/plan-items/{id}/purchase", post(purchases::purchase))
        .route("/funds/{id}/purchase-batch", post(purchases::purchase_batch))
        .route("/votes/{id}/custom-option", post(votes::custom_option))
        .route(
            "/funds/{id}/expenses",
            // Ảnh tối đa 2 MB cộng các trường form.
            get(expenses::list).post(expenses::create).layer(DefaultBodyLimit::max(3 * 1024 * 1024)),
        )
        .route("/funds/{id}/receipts/read", post(expenses::read_receipt).layer(DefaultBodyLimit::max(3 * 1024 * 1024)))
        .route("/expenses/{id}", get(expenses::get))
        .route("/expenses/{id}/receipt", get(expenses::receipt))
        .route("/expenses/{id}/items", put(expenses::edit_items))
        .route("/expenses/{id}/claims", post(expenses::claims))
        .route("/expenses/{id}/cancel", post(expenses::cancel))
        .route("/expenses/{id}/split-equal", post(expenses::split_equal))
        .route("/expenses/{id}/object", post(expenses::object))
        .route("/expenses/{id}/confirm", post(expenses::confirm))
        .route("/trips/{id}/phase", post(trips::set_phase))
        .route("/funds/{id}/settlement", get(settlement::get))
        .route("/funds/{id}/settlement/confirm", post(settlement::confirm))
        .route("/funds/{id}/settlement/resend", post(settlement::resend))
        .route("/funds/{id}/settlement/carry", post(settlement::carry))
        .route("/funds/{id}/settlement/top-up", post(settlement::top_up))
        .route("/funds/{id}/settle", post(settlement::settle))
        .route("/funds/{id}/report", get(settlement::report))
        .route("/funds/{id}/wrapped", get(settlement::wrapped))
        .route("/pay/{code}", get(pay::show).post(pay::submit))
        .route("/shop/{code}", get(swipe::show).post(swipe::submit))
        .route("/funds/{id}/swipe", get(swipe::get))
        .route("/funds/{id}/members/{user_id}/swipe", post(swipe::set))
        .route("/expenses/{id}/swipe-approve", post(swipe::approve))
        .with_state(state)
}

/// Health check cho ALB/ECS: kiểm tra cả kết nối DB.
async fn healthz(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let (one,): (i32,) = store::sqlx::query_as("SELECT 1").fetch_one(&state.pool).await?;
    Ok(Json(json!({ "ok": one == 1, "model": state.llm.model() })))
}
