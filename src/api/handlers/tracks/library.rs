use axum::{extract::State, http::StatusCode, response::IntoResponse};

use crate::app::AppState;

#[utoipa::path(
    method(post),
    path = "/api/library/reindex",
    responses(
        (status = 200, description = "Reindexing triggered successfully")
    )
)]
pub async fn reindex_library(State(state): State<AppState>) -> impl IntoResponse {
    state.library_service().reindex().await;
    StatusCode::OK
}
