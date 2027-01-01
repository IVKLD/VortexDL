use axum::{
    Json,
    extract::{Query, State},
};

use crate::{
    app::AppState,
    domain::SourcePlatform,
    search::{PlaylistByIdQuery, PlaylistDetails, PlaylistResolveRequest, SearchError},
};

#[utoipa::path(
    method(get),
    path = "/api/playlists/resolve",
    params(
        ("url" = String, Query, description = "Playlist URL to resolve")
    ),
    responses(
        (status = 200, description = "Resolved playlist with tracks", body = PlaylistDetails)
    )
)]
pub async fn resolve_playlist(
    State(state): State<AppState>,
    Query(request): Query<PlaylistResolveRequest>,
) -> Result<Json<PlaylistDetails>, SearchError> {
    Ok(Json(
        state.search_service.resolve_playlist(&request.url).await?,
    ))
}

#[utoipa::path(
    method(get),
    path = "/api/playlists/by-id",
    params(
        ("platform" = String, Query, description = "Playlist platform: soundcloud or youtube"),
        ("id" = String, Query, description = "Provider playlist ID")
    ),
    responses(
        (status = 200, description = "Resolved playlist with tracks", body = PlaylistDetails),
        (status = 400, description = "Unsupported platform or invalid playlist ID")
    )
)]
pub async fn resolve_playlist_by_id(
    State(state): State<AppState>,
    Query(query): Query<PlaylistByIdQuery>,
) -> Result<Json<PlaylistDetails>, SearchError> {
    let platform = SourcePlatform::parse(&query.platform)
        .ok_or_else(|| SearchError::UnsupportedPlatform(query.platform.clone()))?;
    Ok(Json(
        state
            .search_service
            .resolve_playlist_by_id(platform, &query.id)
            .await?,
    ))
}
