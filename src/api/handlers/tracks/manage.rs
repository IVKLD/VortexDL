use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};

use crate::{app::AppState, library::LibraryError};

#[utoipa::path(
    method(delete),
    path = "/api/downloads",
    request_body = Vec<i64>,
    responses(
        (status = 200, description = "Tracks deleted successfully")
    )
)]
pub async fn remove_tracks(
    State(state): State<AppState>,
    Json(ids): Json<Vec<i64>>,
) -> Result<impl IntoResponse, LibraryError> {
    state.library_service().remove_tracks(ids).await?;
    Ok(StatusCode::OK)
}
