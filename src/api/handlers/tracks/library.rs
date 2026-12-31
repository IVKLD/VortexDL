use axum::{extract::State, http::StatusCode, response::IntoResponse};

use crate::app::{AppState, reindex_library_with_events};

#[utoipa::path(
    method(post),
    path = "/api/library/reindex",
    responses(
        (status = 200, description = "Reindexing triggered successfully")
    )
)]
pub async fn reindex_library(State(state): State<AppState>) -> impl IntoResponse {
    let sync_service = state.library_sync_service.clone();
    reindex_library_with_events(&state.library, &sync_service, &state.events, |e| {
        tracing::warn!("Library sync state reconciliation failed after reindex: {e}")
    })
    .await;
    StatusCode::OK
}
