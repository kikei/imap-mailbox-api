//! HTTP routes.

mod changes;
mod folders;
mod messages;
mod params;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use serde_json::{Value, json};

use crate::access_log::log_request;
use crate::auth::require_token;
use crate::state::SharedState;

pub fn router(state: SharedState) -> Router {
    let account = "/accounts/{account}";
    let message = "/accounts/{account}/messages/{uid}";
    let api = Router::new()
        .route("/accounts", get(accounts))
        .route(&format!("{account}/folders"), get(folders::list))
        .route(&format!("{account}/counts"), get(folders::counts))
        .route(&format!("{account}/messages"), get(messages::newest))
        .route(&format!("{account}/messages/since"), get(messages::since))
        .route(message, get(messages::read))
        .route(&format!("{message}/seen"), post(changes::seen))
        .route(&format!("{message}/flagged"), post(changes::flagged))
        .route(&format!("{message}/move"), post(changes::move_to))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_token,
        ));
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .merge(api)
        .layer(middleware::from_fn(log_request))
        .with_state(state)
}

/// `GET /accounts`: names of the configured accounts.
async fn accounts(State(state): State<SharedState>) -> Json<Value> {
    let names: Vec<&String> = state.accounts.keys().collect();
    Json(json!({ "accounts": names }))
}
