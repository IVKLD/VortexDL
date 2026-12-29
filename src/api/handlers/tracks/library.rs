use axum::{extract::State, http::StatusCode, response::IntoResponse};

use crate::{
    app::AppState,
    downloader::{OperationProgress, ServerEvent},
};

#[utoipa::path(
    method(post),
    path = "/api/library/reindex",
    responses(
        (status = 200, description = "Reindexing triggered successfully")
    )
)]
pub async fn reindex_library(State(state): State<AppState>) -> impl IntoResponse {
    state.events.publish(ServerEvent::OperationProgress {
        operation: OperationProgress {
            id: "library-reindex".to_string(),
            label: "Reindexing library".to_string(),
            phase: "Scanning music directory...".to_string(),
            current: 0,
            total: None,
            done: false,
            error: None,
        },
    });
    let count = state.library_service().reindex().await;
    if let Err(e) = state.library_sync_service().reconcile_local().await {
        tracing::warn!("Library sync state reconciliation failed after reindex: {e}");
    }
    state.events.publish(ServerEvent::OperationProgress {
        operation: OperationProgress {
            id: "library-reindex".to_string(),
            label: "Reindexing library".to_string(),
            phase: format!("Indexed {count} tracks"),
            current: count as u64,
            total: Some(count as u64),
            done: true,
            error: None,
        },
    });
    StatusCode::OK
}
