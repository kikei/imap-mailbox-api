//! Routes that change a message: read state, flag and folder.

use axum::Json;
use axum::extract::{Path, Query, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::params::{FolderQuery, folder_or_default};
use crate::actions;
use crate::error::ApiError;
use crate::session::with_session;
use crate::state::SharedState;

#[derive(Deserialize)]
pub struct FlaggedBody {
    pub flagged: bool,
}

#[derive(Deserialize)]
pub struct MoveBody {
    pub to: String,
}

/// `POST /accounts/{account}/messages/{uid}/seen`.
pub async fn seen(
    State(state): State<SharedState>,
    Path((account, uid)): Path<(String, u32)>,
    Query(query): Query<FolderQuery>,
) -> Result<Json<Value>, ApiError> {
    let folder = folder_or_default(query.folder, &state);
    with_session(&state, &account, async |s| {
        actions::mark_seen(s, &folder, uid).await
    })
    .await?;
    Ok(ok())
}

/// `POST /accounts/{account}/messages/{uid}/flagged` with `{"flagged": bool}`.
pub async fn flagged(
    State(state): State<SharedState>,
    Path((account, uid)): Path<(String, u32)>,
    Query(query): Query<FolderQuery>,
    Json(body): Json<FlaggedBody>,
) -> Result<Json<Value>, ApiError> {
    let folder = folder_or_default(query.folder, &state);
    with_session(&state, &account, async |s| {
        actions::set_flagged(s, &folder, uid, body.flagged).await
    })
    .await?;
    Ok(ok())
}

/// `POST /accounts/{account}/messages/{uid}/move` with `{"to": "folder"}`.
pub async fn move_to(
    State(state): State<SharedState>,
    Path((account, uid)): Path<(String, u32)>,
    Query(query): Query<FolderQuery>,
    Json(body): Json<MoveBody>,
) -> Result<Json<Value>, ApiError> {
    if body.to.is_empty() {
        return Err(ApiError::BadRequest("`to` is empty".to_owned()));
    }
    let folder = folder_or_default(query.folder, &state);
    with_session(&state, &account, async |s| {
        actions::move_to(s, &folder, uid, &body.to).await
    })
    .await?;
    Ok(ok())
}

fn ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}
