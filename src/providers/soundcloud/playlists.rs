use soundcloud_rs::{
    Client, Playlist, Playlists, PlaylistsQuery, ResolvedResource, SystemPlaylist, Track,
    resize_artwork_url,
};

use crate::{
    infra::net,
    providers::{
        ProviderError,
        soundcloud::{ClientBuilder, SoundCloudProvider},
    },
};

pub struct ResolvedSoundCloudPlaylist {
    pub id: String,
    pub title: String,
    pub author: String,
    pub artwork_url: Option<String>,
    pub permalink_url: String,
    pub duration_ms: Option<i64>,
    pub tracks: Vec<Track>,
}

impl SoundCloudProvider {
    pub async fn search_playlists(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Playlists, soundcloud_rs::Error> {
        let sc_query = PlaylistsQuery {
            q: Some(query.to_string()),
            limit: Some(limit as i32),
            offset: Some(offset as i32),
            linked_partitioning: Some(true),
            ..Default::default()
        };

        self.client.search_playlists(Some(&sc_query)).await
    }

    pub async fn resolve_playlist(
        &self,
        url: &str,
    ) -> Result<ResolvedSoundCloudPlaylist, ProviderError> {
        match resolve_playlist_with_client(&self.client, url).await {
            Ok(playlist) => Ok(playlist),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                if !settings.network.use_proxy || settings.network.fallback_proxies.is_empty() {
                    return Err(direct_err);
                }

                let settings_clone = settings.clone();
                let target_url = url.to_string();

                net::race_proxies(
                    &settings.network.fallback_proxies,
                    settings.network.max_concurrent_proxies,
                    move |proxy| {
                        let settings = settings_clone.clone();
                        let url = target_url.clone();

                        async move {
                            let client = ClientBuilder::new(&settings)
                                .with_proxy(Some(&proxy))
                                .build()
                                .await?;
                            resolve_playlist_with_client(&client, &url).await
                        }
                    },
                )
                .await
            }
        }
    }
}

async fn resolve_playlist_with_client(
    client: &Client,
    url: &str,
) -> Result<ResolvedSoundCloudPlaylist, ProviderError> {
    match client.resolve_url(url).await? {
        ResolvedResource::Playlist(playlist) => {
            let tracks = client.resolve_playlist_tracks(&playlist).await?;
            Ok(resolved_from_playlist(playlist, tracks))
        }
        ResolvedResource::SystemPlaylist(playlist) => {
            let tracks = playlist.tracks.clone().unwrap_or_default();
            Ok(resolved_from_system_playlist(playlist, tracks))
        }
        _ => Err(ProviderError::NotAPlaylist(url.to_string())),
    }
}

fn resolved_from_playlist(playlist: Playlist, tracks: Vec<Track>) -> ResolvedSoundCloudPlaylist {
    let artwork_url = playlist
        .artwork_url
        .as_deref()
        .map(|url| resize_artwork_url(url, "t500x500"));
    let duration_ms = playlist.duration.or_else(|| sum_duration(&tracks));
    build_resolved_playlist(
        playlist
            .id
            .map(|id| id.to_string())
            .or(playlist.urn)
            .or(playlist.permalink_url.clone()),
        playlist.title,
        playlist.user.and_then(|u| u.username),
        "Unknown",
        artwork_url,
        playlist.permalink_url,
        duration_ms,
        tracks,
    )
}

fn resolved_from_system_playlist(
    playlist: SystemPlaylist,
    tracks: Vec<Track>,
) -> ResolvedSoundCloudPlaylist {
    let artwork_url = playlist
        .artwork_url
        .or(playlist.calculated_artwork_url)
        .map(|url| resize_artwork_url(&url, "t500x500"));
    let author = playlist
        .user
        .and_then(|u| u.username)
        .or_else(|| playlist.made_for.and_then(|u| u.username));
    let duration_ms = sum_duration(&tracks);
    build_resolved_playlist(
        playlist
            .id
            .or(playlist.urn)
            .or(playlist.permalink_url.clone()),
        playlist.title,
        author,
        "SoundCloud",
        artwork_url,
        playlist.permalink_url,
        duration_ms,
        tracks,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_resolved_playlist(
    id: Option<String>,
    title: Option<String>,
    author: Option<String>,
    author_fallback: &str,
    artwork_url: Option<String>,
    permalink_url: Option<String>,
    duration_ms: Option<i64>,
    tracks: Vec<Track>,
) -> ResolvedSoundCloudPlaylist {
    ResolvedSoundCloudPlaylist {
        id: id.unwrap_or_default(),
        title: title.unwrap_or_else(|| "Untitled playlist".to_string()),
        author: author.unwrap_or_else(|| author_fallback.to_string()),
        artwork_url,
        permalink_url: permalink_url.unwrap_or_default(),
        duration_ms,
        tracks,
    }
}

fn sum_duration(tracks: &[Track]) -> Option<i64> {
    let total: i64 = tracks.iter().filter_map(|track| track.duration).sum();
    (total > 0).then_some(total)
}
