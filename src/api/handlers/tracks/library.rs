use axum::{extract::State, http::StatusCode, response::IntoResponse};

use crate::{app::AppState, downloader::ServerEvent};

#[utoipa::path(
    method(post),
    path = "/api/library/reindex",
    responses(
        (status = 200, description = "Reindexing triggered successfully")
    )
)]
pub async fn reindex_library(State(state): State<AppState>) -> impl IntoResponse {
    state.events.publish(ServerEvent::operation(
        "library-reindex",
        "Reindexing library",
        "Scanning music directory...",
        0,
        None,
        false,
        None,
    ));
    let count = state.library_service().reindex().await;
    if let Err(e) = state.library_sync_service().reconcile_local().await {
        tracing::warn!("Library sync state reconciliation failed after reindex: {e}");
    }
    state.events.publish(ServerEvent::operation(
        "library-reindex",
        "Reindexing library",
        format!("Indexed {count} tracks"),
        count as u64,
        Some(count as u64),
        true,
        None,
    ));
    StatusCode::OK
}
