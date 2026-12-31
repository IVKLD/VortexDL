pub mod client;
pub mod discovery;
pub mod playlists;
pub mod resolve;
pub mod restriction;
#[cfg(test)]
mod tests;
pub mod transcoding;
pub mod waveform;

use std::sync::Arc;

pub use client::ClientBuilder;
use soundcloud_rs::{Client, Tracks, TracksQuery};
use url::Url;

use crate::{
    downloader::DownloadTask,
    infra,
    infra::net::HttpClientPool,
    providers::{ProgressCallback, ProviderError},
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct SoundCloudProvider {
    client: Arc<Client>,
    settings: SettingsManager,
    http_clients: HttpClientPool,
}

impl SoundCloudProvider {
    pub fn new(
        client: Arc<Client>,
        settings: SettingsManager,
        http_clients: HttpClientPool,
    ) -> Self {
        Self {
            client,
            settings,
            http_clients,
        }
    }

    pub async fn sync_client_id(&self) -> Result<(), ProviderError> {
        let active_client_id = self.client.get_client_id_value().await;
        let mut current_settings = self.settings.read().await.clone();
        if current_settings.soundcloud.cached_client_id.as_ref() != Some(&active_client_id) {
            current_settings.soundcloud.cached_client_id = Some(active_client_id);
            self.settings.update(current_settings).await?;
        }
        Ok(())
    }

    pub async fn stream(
        &self,
        source: &soundcloud_rs::StreamSource,
        range: Option<&str>,
    ) -> Result<soundcloud_rs::StreamResponse, soundcloud_rs::Error> {
        self.client.stream_source(source, range).await
    }

    pub async fn search_tracks(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Tracks, soundcloud_rs::Error> {
        let sc_query = TracksQuery {
            q: Some(query.to_string()),
            limit: Some(limit as i32),
            offset: Some(offset as i32),
            ..Default::default()
        };

        self.client.search_tracks(Some(&sc_query)).await
    }

    pub async fn download(
        &self,
        task: &mut DownloadTask,
        on_progress: Option<ProgressCallback>,
    ) -> Result<(), ProviderError> {
        let stream = self.resolve_stream(None, task.track.id).await?;
        if task.track.permalink_url.is_none() {
            task.track.permalink_url = Url::parse(&stream.url).ok();
        }

        self.client
            .download_stream(&stream, &task.file_path, on_progress.as_ref())
            .await?;

        infra::verify_audio_file(&task.file_path, 0).await?;
        Ok(())
    }
}
