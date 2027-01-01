use std::future::Future;

use soundcloud_rs::{
    Client, Playlist, Playlists, PlaylistsQuery, ResolvedResource, SystemPlaylist, Track,
    resize_artwork_url,
};

use crate::{
    infra::net,
    providers::{
        ProviderError, ResolvedPlaylist,
        soundcloud::{ClientBuilder, SoundCloudProvider},
    },
};

impl SoundCloudProvider {
    pub async fn search_playlists(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Playlists, ProviderError> {
        let sc_query = PlaylistsQuery {
            q: Some(query.to_string()),
            limit: Some(limit as i32),
            offset: Some(offset as i32),
            linked_partitioning: Some(true),
            ..Default::default()
        };

        let direct = self
            .client()
            .search_playlists(Some(&sc_query))
            .await
            .map_err(ProviderError::from);
        self.with_fallback(direct, move |client| {
            let sc_query = sc_query.clone();
            async move {
                client
                    .search_playlists(Some(&sc_query))
                    .await
                    .map_err(ProviderError::from)
            }
        })
        .await
    }

    pub async fn resolve_playlist(
        &self,
        url: &str,
    ) -> Result<ResolvedPlaylist<Track>, ProviderError> {
        let direct = resolve_playlist_with_client(&self.client(), url).await;
        let target_url = url.to_string();
        self.with_fallback(direct, move |client| {
            let url = target_url.clone();
            async move { resolve_playlist_with_client(&client, &url).await }
        })
        .await
    }

    pub async fn resolve_playlist_by_id(
        &self,
        id: &str,
    ) -> Result<ResolvedPlaylist<Track>, ProviderError> {
        let direct = resolve_playlist_by_id_with_client(&self.client(), id).await;
        let target_id = id.to_string();
        self.with_fallback(direct, move |client| {
            let id = target_id.clone();
            async move { resolve_playlist_by_id_with_client(&client, &id).await }
        })
        .await
    }

    async fn with_fallback<T, F, Fut>(
        &self,
        direct: Result<T, ProviderError>,
        call: F,
    ) -> Result<T, ProviderError>
    where
        T: Send + 'static,
        F: Fn(Client) -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Result<T, ProviderError>> + Send + 'static,
    {
        let direct_err = match direct {
            Ok(value) => return Ok(value),
            Err(err) => err,
        };
        let settings = self.settings.read().await.clone();
        net::race_fallback_clients(
            &settings,
            direct_err,
            |settings, proxy| async move {
                ClientBuilder::new(&settings)
                    .with_proxy(Some(&proxy))
                    .build()
                    .await
            },
            move |client, _proxy| {
                let call = call.clone();
                async move { call(client).await }
            },
        )
        .await
    }
}

async fn resolve_playlist_by_id_with_client(
    client: &Client,
    id: &str,
) -> Result<ResolvedPlaylist<Track>, ProviderError> {
    let playlist = client.get_playlist(id).await?;
    let tracks = client.resolve_playlist_tracks(&playlist).await?;
    Ok(resolved_from_playlist(playlist, tracks))
}

async fn resolve_playlist_with_client(
    client: &Client,
    url: &str,
) -> Result<ResolvedPlaylist<Track>, ProviderError> {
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

fn resolved_from_playlist(playlist: Playlist, tracks: Vec<Track>) -> ResolvedPlaylist<Track> {
    let artwork_url = playlist
        .artwork_url
        .as_deref()
        .map(|url| resize_artwork_url(url, "t500x500"));
    let duration_ms = playlist.duration.or_else(|| sum_duration(&tracks));
    let id = playlist
        .id
        .map(|id| id.to_string())
        .or(playlist.urn)
        .or_else(|| playlist.permalink_url.clone());
    let author = playlist.user.and_then(|user| user.username);

    ResolvedPlaylist {
        id: id.unwrap_or_default(),
        title: playlist
            .title
            .unwrap_or_else(|| "Untitled playlist".to_string()),
        author: author.unwrap_or_else(|| "Unknown".to_string()),
        artwork_url,
        permalink_url: playlist.permalink_url.unwrap_or_default(),
        duration_ms,
        tracks,
    }
}

fn resolved_from_system_playlist(
    playlist: SystemPlaylist,
    tracks: Vec<Track>,
) -> ResolvedPlaylist<Track> {
    let artwork_url = playlist
        .artwork_url
        .or(playlist.calculated_artwork_url)
        .map(|url| resize_artwork_url(&url, "t500x500"));
    let author = playlist
        .user
        .and_then(|user| user.username)
        .or_else(|| playlist.made_for.and_then(|user| user.username));
    let duration_ms = sum_duration(&tracks);
    let id = playlist
        .id
        .or(playlist.urn)
        .or_else(|| playlist.permalink_url.clone());

    ResolvedPlaylist {
        id: id.unwrap_or_default(),
        title: playlist
            .title
            .unwrap_or_else(|| "Untitled playlist".to_string()),
        author: author.unwrap_or_else(|| "SoundCloud".to_string()),
        artwork_url,
        permalink_url: playlist.permalink_url.unwrap_or_default(),
        duration_ms,
        tracks,
    }
}

fn sum_duration(tracks: &[Track]) -> Option<i64> {
    let total: i64 = tracks.iter().filter_map(|track| track.duration).sum();
    (total > 0).then_some(total)
}
