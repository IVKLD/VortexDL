use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};

use crate::{
    api::types::{DownloadRequest, DownloadStartResponse},
    app::AppState,
    downloader::DownloadError,
};

#[utoipa::path(
    method(post),
    path = "/api/download/player",
    request_body = DownloadRequest,
    responses(
        (status = 202, description = "Track queued for library download and player sync", body = DownloadStartResponse),
        (status = 409, description = "No configured and enabled ADB player is connected, or URL is already processing")
    )
)]
pub async fn start_player_download(
    State(state): State<AppState>,
    Json(body): Json<DownloadRequest>,
) -> Result<impl IntoResponse, DownloadError> {
    let status = state.download_service().enqueue_to_player(body.url).await?;
    Ok((StatusCode::ACCEPTED, Json(status)))
}
