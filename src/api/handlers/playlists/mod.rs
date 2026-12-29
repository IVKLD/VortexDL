use axum::{Json, extract::State};

use crate::{
    app::AppState,
    search::{PlaylistDetails, PlaylistResolveRequest, SearchError},
};

#[utoipa::path(
    method(post),
    path = "/api/playlists/resolve",
    request_body = PlaylistResolveRequest,
    responses(
        (status = 200, description = "Resolved playlist with tracks", body = PlaylistDetails)
    )
)]
pub async fn resolve_playlist(
    State(state): State<AppState>,
    Json(body): Json<PlaylistResolveRequest>,
) -> Result<Json<PlaylistDetails>, SearchError> {
    Ok(Json(
        state.search_service().resolve_playlist(&body.url).await?,
    ))
}
