mod client;
pub mod discovery;
pub mod playlist;
pub mod resolve;
#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use client::ClientBuilder;
use yt_audio_downloader::{AudioFormat, Client};

use crate::{
    downloader::DownloadTask,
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

        Ok(())
    }
}
