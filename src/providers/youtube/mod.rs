mod client;
pub mod discovery;
pub mod playlist;
pub mod resolve;
mod search;
#[cfg(test)]
mod tests;

use std::{path::Path, sync::Arc};

pub use client::ClientBuilder;
use yt_audio_downloader::{AudioByteStream, AudioFormat, AudioStreamResponse, Client};

use crate::{
    infra::net,
    providers::{ProgressCallback, ProviderError},
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct YouTubeProvider {
    pub(crate) client: Arc<Client>,
    settings: SettingsManager,
}

impl YouTubeProvider {
    pub fn new(client: Arc<Client>, settings: SettingsManager) -> Self {
        Self { client, settings }
    }

    pub async fn download(
        &self,
        file_path: &Path,
        url_or_id: &str,
        on_progress: Option<ProgressCallback>,
    ) -> Result<(), ProviderError> {
        let direct_err = match self
            .client
            .download(url_or_id, file_path, AudioFormat::Mp3, on_progress.as_ref())
            .await
        {
            Ok(downloaded) => {
                move_downloaded_file(&downloaded.file_path, file_path).await?;
                return Ok(());
            }
            Err(err) => ProviderError::from(err),
        };
        let settings = self.settings.read().await.clone();
        let path = file_path.to_path_buf();
        let target = url_or_id.to_string();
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
                let path = path.clone();
                let target = target.clone();
                let on_progress = on_progress.clone();
                async move {
                    let downloaded = client
                        .download(&target, &path, AudioFormat::Mp3, on_progress.as_ref())
                        .await?;
                    move_downloaded_file(&downloaded.file_path, &path).await?;
                    Ok(())
                }
            },
        )
        .await
    }

    pub async fn stream_from_info(
        &self,
        info: &AudioStreamResponse,
        start: u64,
        end: Option<u64>,
        proxy_url: Option<&str>,
    ) -> Result<AudioByteStream, ProviderError> {
        let client = match proxy_url {
            Some(proxy) => {
                let settings = self.settings.read().await.clone();
                Arc::new(
                    ClientBuilder::new(&settings)
                        .with_proxy(Some(proxy))
                        .build()
                        .await?,
                )
            }
            None => self.client.clone(),
        };

        client
            .stream_from_info(info, start, end)
            .await
            .map_err(ProviderError::from)
    }
}

async fn move_downloaded_file(actual: &Path, expected: &Path) -> Result<(), ProviderError> {
    if actual != expected {
        tokio::fs::rename(actual, expected).await?;
    }
    Ok(())
}
