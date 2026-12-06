//! Message listings and single messages (read only).

use axum::Json;
use axum::extract::{Path, Query, State};

use super::params::{DetailQuery, ListQuery, folder_or_default};
use crate::detail::{self, Detail};
use crate::error::ApiError;
use crate::session::with_session;
use crate::state::SharedState;
use crate::summaries::{self, Page};

/// `GET /accounts/{account}/messages`: newest first.
pub async fn newest(
    State(state): State<SharedState>,
    Path(account): Path<String>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Page>, ApiError> {
    let filter = query.filter();
    let folder = folder_or_default(query.folder, &state);
    let page = with_session(&state, &account, async |s| {
        summaries::newest(s, &folder, query.before_uid, &filter).await
    })
    .await?;
    Ok(Json(page))
}

/// `GET /accounts/{account}/messages/since`: oldest first, after a UID.
pub async fn since(
    State(state): State<SharedState>,
    Path(account): Path<String>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Page>, ApiError> {
    let since_uid = query.since_uid.ok_or_else(|| {
        ApiError::BadRequest("since_uid is required".to_owned())
    })?;
    let filter = query.filter();
    let folder = folder_or_default(query.folder, &state);
    let page = with_session(&state, &account, async |s| {
        summaries::since(s, &folder, since_uid, &filter).await
    })
    .await?;
    Ok(Json(page))
}

/// `GET /accounts/{account}/messages/{uid}`.
pub async fn read(
    State(state): State<SharedState>,
    Path((account, uid)): Path<(String, u32)>,
    Query(query): Query<DetailQuery>,
) -> Result<Json<Detail>, ApiError> {
    let folder = folder_or_default(query.folder, &state);
    let detail = with_session(&state, &account, async |s| {
        detail::read(s, &folder, uid, query.html).await
    })
    .await?;
    Ok(Json(detail))
}
