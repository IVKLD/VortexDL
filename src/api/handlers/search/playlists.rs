use axum::{
    Json,
    extract::{Query, State},
    response::IntoResponse,
};

use crate::{
    app::AppState,
    search::{PlaylistQuery, PlaylistSearchResponse, SearchError},
};

#[utoipa::path(
    method(get),
    path = "/api/search/playlists",
    params(
        ("query" = String, Query, description = "Search query"),
        ("limit" = Option<i32>, Query, description = "Max results to return"),
        ("offset" = Option<i32>, Query, description = "Result offset for pagination")
    ),
    responses(
        (status = 200, description = "Playlist search results", body = PlaylistSearchResponse)
    )
)]
pub async fn search_playlists(
    State(state): State<AppState>,
    Query(params): Query<PlaylistQuery>,
) -> Result<impl IntoResponse, SearchError> {
    let response = state.search_service().search_playlists(params).await?;
    Ok(Json(response))
}
