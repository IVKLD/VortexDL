mod client;
pub mod discovery;
pub mod playlists;
mod protocols;
pub mod resolve;
pub mod restriction;
#[cfg(test)]
mod tests;
pub mod transcoding;
pub mod waveform;

use std::{
    path::Path,
    sync::{Arc, RwLock},
};

pub use client::ClientBuilder;
use soundcloud_rs::{Client, StreamResponse, StreamSource, Tracks, TracksQuery};

use crate::{
    infra::net::{self, HttpClientPool},
    providers::{ProgressCallback, ProviderError},
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct SoundCloudProvider {
    client: Arc<RwLock<Arc<Client>>>,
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
            client: Arc::new(RwLock::new(client)),
            settings,
            http_clients,
        }
    }

    pub(crate) fn client(&self) -> Arc<Client> {
        self.client
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    fn replace_client(&self, client: Client) {
        *self.client.write().unwrap_or_else(|err| err.into_inner()) = Arc::new(client);
    }

    pub async fn sync_client_id(&self) -> Result<(), ProviderError> {
        let active_client_id = self.client().get_client_id_value().await;
        let mut current_settings = self.settings.read().await.clone();
        if current_settings.soundcloud.cached_client_id.as_ref() != Some(&active_client_id) {
            current_settings.soundcloud.cached_client_id = Some(active_client_id);
            self.settings.update(current_settings).await?;
        }
        Ok(())
    }

    pub async fn search_tracks(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Tracks, ProviderError> {
        let sc_query = TracksQuery {
            q: Some(query.to_string()),
            limit: Some(limit as i32),
            offset: Some(offset as i32),
            ..Default::default()
        };

        let client = self.client();
        match client.search_tracks(Some(&sc_query)).await {
            Ok(tracks) => Ok(tracks),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                net::race_fallback_clients(
                    &settings,
                    ProviderError::from(direct_err),
                    |settings, proxy| async move {
                        ClientBuilder::new(&settings)
                            .with_proxy(Some(&proxy))
                            .build()
                            .await
                    },
                    move |client, _proxy| {
                        let sc_query = sc_query.clone();
                        async move {
                            client
                                .search_tracks(Some(&sc_query))
                                .await
                                .map_err(ProviderError::from)
                        }
                    },
                )
                .await
            }
        }
    }

    pub async fn download(
        &self,
        track_id: i64,
        file_path: &Path,
        on_progress: Option<ProgressCallback>,
    ) -> Result<(), ProviderError> {
        let stream = self.resolve_stream(None, track_id).await?;
        self.download_resolved(file_path, &stream, on_progress)
            .await
    }

    async fn download_resolved(
        &self,
        file_path: &Path,
        stream: &StreamSource,
        on_progress: Option<ProgressCallback>,
    ) -> Result<(), ProviderError> {
        let client = self.client();
        client
            .download_stream(stream, file_path, on_progress.as_ref())
            .await?;
        Ok(())
    }

    pub async fn stream_source(
        &self,
        source: &StreamSource,
        range: Option<&str>,
    ) -> Result<StreamResponse, ProviderError> {
        let client = self.client();
        client
            .stream_source(source, range)
            .await
            .map_err(ProviderError::from)
    }
}
