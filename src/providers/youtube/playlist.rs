use url::Url;
use yt_audio_downloader::{Client, VideoMetadata};

use crate::{
    domain::DiscoveredTrack,
    infra::net,
    providers::{
        ProviderError, ResolvedPlaylist,
        youtube::{ClientBuilder, YouTubeProvider},
    },
};

mod fetch;
mod parse;
mod renderers;

use fetch::fetch_playlist_page;
#[cfg(test)]
pub(super) use parse::{
    extract_continuation_page, extract_initial_data, extract_playlist_author,
    extract_playlist_continuation, extract_playlist_title, extract_playlist_videos,
};

impl YouTubeProvider {
    pub async fn resolve_playlist(
        &self,
        url: &Url,
    ) -> Result<ResolvedPlaylist<DiscoveredTrack>, ProviderError> {
        let playlist_id = extract_playlist_id(url.as_str())?;
        self.resolve_playlist_with_fallback(url, &playlist_id).await
    }

    pub async fn resolve_playlist_by_id(
        &self,
        playlist_id: &str,
    ) -> Result<ResolvedPlaylist<DiscoveredTrack>, ProviderError> {
        let id = extract_playlist_id(playlist_id)?;
        let url = Url::parse(&format!("https://www.youtube.com/playlist?list={id}"))?;
        self.resolve_playlist_with_fallback(&url, &id).await
    }

    async fn resolve_playlist_with_fallback(
        &self,
        url: &Url,
        playlist_id: &str,
    ) -> Result<ResolvedPlaylist<DiscoveredTrack>, ProviderError> {
        match resolve_playlist_with_client(&self.client, url, playlist_id).await {
            Ok(playlist) => Ok(playlist),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                let target_url = url.clone();
                let target_id = playlist_id.to_string();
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
                        let url = target_url.clone();
                        let playlist_id = target_id.clone();
                        async move { resolve_playlist_with_client(&client, &url, &playlist_id).await }
                    },
                )
                .await
            }
        }
    }
}

fn extract_playlist_id(input: &str) -> Result<String, ProviderError> {
    yt_audio_downloader::extract_playlist_id(input)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| ProviderError::NotAPlaylist(input.to_string()))
}

async fn resolve_playlist_with_client(
    client: &Client,
    url: &Url,
    playlist_id: &str,
) -> Result<ResolvedPlaylist<DiscoveredTrack>, ProviderError> {
    let mut page_title = None;
    let mut page_author = None;

    if let Ok(page) = fetch_playlist_page(client, playlist_id).await {
        page_title = page.title.filter(|title| !title.trim().is_empty());
        page_author = page.author.filter(|author| !author.trim().is_empty());
        if !page.videos.is_empty() {
            return Ok(build_resolved(
                url,
                playlist_id,
                page_title,
                page_author,
                page.videos,
            ));
        }
    }

    let videos = client.fetch_playlist(playlist_id).await?;
    Ok(build_resolved(
        url,
        playlist_id,
        page_title,
        page_author,
        videos,
    ))
}

fn build_resolved(
    url: &Url,
    playlist_id: &str,
    title: Option<String>,
    author: Option<String>,
    videos: Vec<VideoMetadata>,
) -> ResolvedPlaylist<DiscoveredTrack> {
    let tracks: Vec<DiscoveredTrack> = videos.iter().map(DiscoveredTrack::from).collect();
    let author = author
        .or_else(|| videos.first().map(|video| video.author.clone()))
        .filter(|author| !author.trim().is_empty())
        .unwrap_or_else(|| "YouTube".to_string());

    ResolvedPlaylist {
        id: playlist_id.to_string(),
        title: title.unwrap_or_else(|| "YouTube Playlist".to_string()),
        author,
        artwork_url: tracks
            .first()
            .and_then(|track| track.artwork_url.as_ref())
            .map(ToString::to_string),
        permalink_url: url.to_string(),
        duration_ms: None,
        tracks,
    }
}
