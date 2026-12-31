pub mod client;
pub mod discovery;
pub mod playlist;
pub mod resolve;
#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use client::ClientBuilder;
use yt_audio_downloader::{
    AudioByteStream, AudioFormat, AudioStreamResponse, Client, VideoMetadata,
};

use crate::{
    downloader::DownloadTask,
    infra,
    providers::{ProgressCallback, ProviderError},
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct YouTubeProvider {
    client: Arc<Client>,
    settings: SettingsManager,
}

impl YouTubeProvider {
    pub fn new(client: Arc<Client>, settings: SettingsManager) -> Self {
        Self { client, settings }
    }

    /// Stream audio bytes for a resolved stream info within a byte range.
    pub async fn stream(
        &self,
        info: &AudioStreamResponse,
        start_offset: u64,
        end_offset: Option<u64>,
    ) -> Result<AudioByteStream, ProviderError> {
        let stream = self
            .client
            .stream_from_info(info, start_offset, end_offset)
            .await?;
        Ok(stream)
    }

    pub fn is_youtube_url(&self, query: &str) -> bool {
        yt_audio_downloader::is_youtube_url(query)
    }

    pub async fn fetch_metadata(&self, url: &str) -> Option<VideoMetadata> {
        self.client.fetch_metadata(url).await.ok()
    }

    pub async fn search_page(
        &self,
        query: &str,
        continuation: Option<&str>,
    ) -> Option<(Vec<VideoMetadata>, Option<String>)> {
        self.client.search_page(query, continuation).await.ok()
    }

    pub async fn download(
        &self,
        task: &DownloadTask,
        url_or_id: &str,
        on_progress: Option<ProgressCallback>,
    ) -> Result<(), ProviderError> {
        self.client
            .download(
                url_or_id,
                &task.file_path,
                AudioFormat::Mp3,
                on_progress.as_ref(),
            )
            .await?;

        infra::verify_audio_file(&task.file_path, 0).await?;
        Ok(())
    }
}
