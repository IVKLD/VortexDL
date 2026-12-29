use axum::{
    Json,
    extract::{Path, Query, Request, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;

use crate::{
    app::AppState,
    stream::{StreamError, WaveformResponse},
};

#[derive(Debug, Deserialize, Clone)]
pub struct StreamQuery {
    pub url: Option<String>,
}

#[utoipa::path(
    method(get),
    path = "/api/stream/{id}",
    params(
        ("id" = i64, Path, description = "Track ID to stream"),
        ("url" = Option<String>, Query, description = "Track permalink or source URL")
    ),
    responses(
        (status = 200, description = "Audio stream of track file or remote audio stream"),
        (status = 206, description = "Partial content audio stream"),
        (status = 422, description = "Track is DRM-protected or encrypted and cannot be played")
    )
)]
pub async fn stream_audio(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<StreamQuery>,
    req: Request,
) -> Result<Response, StreamError> {
    state.stream_service().serve(id, params.url, req).await
}

#[utoipa::path(
    method(get),
    path = "/api/stream/{id}/probe",
    params(
        ("id" = i64, Path, description = "Track ID to probe"),
        ("url" = Option<String>, Query, description = "Track permalink or source URL")
    ),
    responses(
        (status = 204, description = "Track is playable: local file exists or remote stream resolved"),
        (status = 422, description = "Track is DRM-protected or encrypted and cannot be played")
    )
)]
pub async fn stream_probe(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<StreamQuery>,
) -> Result<StatusCode, StreamError> {
    state.stream_service().probe(id, params.url).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    method(get),
    path = "/api/stream/{id}/waveform",
    params(
        ("id" = i64, Path, description = "SoundCloud track ID")
    ),
    responses(
        (status = 200, description = "Normalized SoundCloud waveform samples", body = WaveformResponse)
    )
)]
pub async fn stream_waveform(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<WaveformResponse>, StreamError> {
    Ok(Json(state.stream_service().waveform(id).await?))
}
