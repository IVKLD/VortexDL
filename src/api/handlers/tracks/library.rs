use axum::{extract::State, http::StatusCode};

use crate::{
    app::{AppState, reindex_library_with_events},
    library::LibraryError,
};

#[utoipa::path(
    method(post),
    path = "/api/library/reindex",
    responses(
        (status = 200, description = "Reindexing triggered successfully")
    )
)]
pub async fn reindex_library(State(state): State<AppState>) -> Result<StatusCode, LibraryError> {
    let sync_service = state.library_sync_service.clone();
    reindex_library_with_events(&state.library, &sync_service, &state.events).await?;
    Ok(StatusCode::OK)
}
