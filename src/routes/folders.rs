//! `GET /accounts/{account}/folders` and `.../counts`.

use axum::Json;
use axum::extract::{Path, Query, State};
use serde_json::{Value, json};

use super::params::CountsQuery;
use crate::error::ApiError;
use crate::folders;
use crate::session::with_session;
use crate::state::SharedState;

pub async fn list(
    State(state): State<SharedState>,
    Path(account): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let folders =
        with_session(&state, &account, async |s| folders::list(s).await)
            .await?;
    Ok(Json(json!({ "folders": folders })))
}

pub async fn counts(
    State(state): State<SharedState>,
    Path(account): Path<String>,
    Query(query): Query<CountsQuery>,
) -> Result<Json<Value>, ApiError> {
    let wanted = query.folder_list();
    let counts = with_session(&state, &account, async |s| {
        folders::counts(s, wanted).await
    })
    .await?;
    Ok(Json(json!({ "counts": counts })))
}
