pub mod client;
pub mod discovery;
pub mod download;
pub mod playlist;
pub mod resolve;
pub mod search;
pub mod stream;
#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use client::ClientBuilder;
use yt_audio_downloader::Client;

use crate::settings::SettingsManager;

#[derive(Clone)]
pub struct YouTubeProvider {
    client: Arc<Client>,
    settings: SettingsManager,
}

impl YouTubeProvider {
    pub fn new(client: Arc<Client>, settings: SettingsManager) -> Self {
        Self { client, settings }
    }
}
