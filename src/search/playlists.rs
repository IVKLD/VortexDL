use serde::{Deserialize, Serialize};
use soundcloud_rs::Track;
use url::Url;
use utoipa::ToSchema;

use crate::{
    domain::{DiscoveredTrack, SourcePlatform},
    providers::{ProviderError, ResolvedPlaylist},
    search::{SearchError, SearchService, SearchTrackItem, types::normalize_query_params},
};

#[derive(Debug, Deserialize)]
pub struct PlaylistQuery {
    pub query: String,
    pub limit: Option<i32>,
    pub offset: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct PlaylistByIdQuery {
    pub platform: String,
    pub id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistResolveRequest {
    #[schema(value_type = String)]
    pub url: Url,
}

#[derive(Debug, Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub title: String,
    pub author: String,
    pub artwork_url: Option<String>,
    pub track_count: usize,
    pub duration_ms: Option<i64>,
    pub permalink_url: String,
}

#[derive(Debug, Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetails {
    pub id: String,
    pub title: String,
    pub author: String,
    pub artwork_url: Option<String>,
    pub track_count: usize,
    pub duration_ms: Option<i64>,
    pub permalink_url: String,
    pub tracks: Vec<SearchTrackItem>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSearchResponse {
    pub playlists: Vec<PlaylistSummary>,
    pub has_more: bool,
}

impl SearchService {
    pub async fn search_playlists(
        &self,
        params: PlaylistQuery,
    ) -> Result<PlaylistSearchResponse, SearchError> {
        let (query, limit, offset) =
            normalize_query_params(&params.query, params.limit, params.offset)?;

        let results = self
            .soundcloud
            .search_playlists(query, limit, offset)
            .await?;
        let has_more = results.next_href.is_some();
        let playlists = results
            .collection
            .into_iter()
            .filter_map(playlist_summary_from_soundcloud)
            .collect();

        Ok(PlaylistSearchResponse {
            playlists,
            has_more,
        })
    }

    pub async fn resolve_playlist(&self, url: &Url) -> Result<PlaylistDetails, SearchError> {
        match SourcePlatform::detect_from_url_str(url.as_str()) {
            SourcePlatform::SoundCloud => self.resolve_soundcloud_playlist(url).await,
            SourcePlatform::YouTube => self.resolve_youtube_playlist(url).await,
            SourcePlatform::Local => {
                Err(ProviderError::UnsupportedPlatform(url.to_string()).into())
            }
        }
    }

    pub async fn resolve_playlist_by_id(
        &self,
        platform: SourcePlatform,
        id: &str,
    ) -> Result<PlaylistDetails, SearchError> {
        if id.trim().is_empty() {
            return Err(SearchError::InvalidPlaylistId);
        }
        match platform {
            SourcePlatform::SoundCloud => {
                let resolved = self.soundcloud.resolve_playlist_by_id(id).await?;
                let fallback = format!("https://soundcloud.com/playlists/{id}");
                Ok(self.finish_soundcloud_playlist(resolved, fallback))
            }
            SourcePlatform::YouTube => {
                let resolved = self.youtube.resolve_playlist_by_id(id).await?;
                Ok(self.finish_youtube_playlist(resolved))
            }
            SourcePlatform::Local => Err(SearchError::UnsupportedPlatform(
                platform.as_str().to_string(),
            )),
        }
    }

    async fn resolve_soundcloud_playlist(&self, url: &Url) -> Result<PlaylistDetails, SearchError> {
        let resolved = self.soundcloud.resolve_playlist(url.as_str()).await?;
        Ok(self.finish_soundcloud_playlist(resolved, url.to_string()))
    }

    fn finish_soundcloud_playlist(
        &self,
        mut resolved: ResolvedPlaylist<Track>,
        fallback_permalink: String,
    ) -> PlaylistDetails {
        let mut tracks = Vec::with_capacity(resolved.tracks.len());

        for track in std::mem::take(&mut resolved.tracks) {
            let Some(id) = track.id else { continue };
            self.cache.insert_soundcloud_track(id, track.clone());
            tracks.push(SearchTrackItem::from_soundcloud_track(id, track));
        }

        resolved.duration_ms = resolved.duration_ms.or_else(|| total_duration_ms(&tracks));
        if resolved.permalink_url.is_empty() {
            resolved.permalink_url = fallback_permalink;
        }
        finish_playlist(resolved, tracks)
    }

    async fn resolve_youtube_playlist(&self, url: &Url) -> Result<PlaylistDetails, SearchError> {
        let resolved = self.youtube.resolve_playlist(url).await?;
        Ok(self.finish_youtube_playlist(resolved))
    }

    fn finish_youtube_playlist(
        &self,
        mut resolved: ResolvedPlaylist<DiscoveredTrack>,
    ) -> PlaylistDetails {
        let mut tracks = Vec::with_capacity(resolved.tracks.len());

        for track in std::mem::take(&mut resolved.tracks) {
            let permalink_url = track.permalink_url.as_ref().map(|u| u.to_string());
            if let Some(permalink) = permalink_url.as_deref()
                && let Ok(video_id) = yt_audio_downloader::extract_video_id(permalink)
            {
                self.cache.insert_youtube_id(track.id, video_id);
            }
            tracks.push(SearchTrackItem::from_discovered_track(track));
        }

        resolved.duration_ms = total_duration_ms(&tracks);
        finish_playlist(resolved, tracks)
    }
}

fn finish_playlist<T>(
    resolved: ResolvedPlaylist<T>,
    tracks: Vec<SearchTrackItem>,
) -> PlaylistDetails {
    PlaylistDetails {
        id: resolved.id,
        title: resolved.title,
        author: resolved.author,
        artwork_url: resolved.artwork_url,
        permalink_url: resolved.permalink_url,
        duration_ms: resolved.duration_ms,
        track_count: tracks.len(),
        tracks,
    }
}

fn playlist_summary_from_soundcloud(playlist: soundcloud_rs::Playlist) -> Option<PlaylistSummary> {
    let permalink_url = playlist.permalink_url.clone()?;
    let id = playlist
        .id
        .map(|id| id.to_string())
        .or(playlist.urn)
        .unwrap_or_else(|| permalink_url.clone());
    let artist = playlist
        .user
        .and_then(|user| user.username)
        .unwrap_or_else(|| "Unknown".to_string());
    let artwork_url = playlist
        .artwork_url
        .as_deref()
        .map(|url| soundcloud_rs::resize_artwork_url(url, "t200x200"));

    Some(PlaylistSummary {
        id,
        title: playlist
            .title
            .unwrap_or_else(|| "Untitled playlist".to_string()),
        author: artist,
        artwork_url,
        track_count: playlist.track_count.unwrap_or(0).max(0) as usize,
        duration_ms: playlist.duration,
        permalink_url,
    })
}

fn total_duration_ms(tracks: &[SearchTrackItem]) -> Option<i64> {
    let total: i64 = tracks.iter().filter_map(|track| track.duration).sum();
    (total > 0).then_some(total)
}
