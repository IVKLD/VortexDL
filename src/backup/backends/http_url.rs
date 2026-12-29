use reqwest::{Client, StatusCode};
use tracing::debug;

use crate::backup::error::BackupError;

pub struct HttpUrlBackend {
    client: Client,
    url: String,
}

impl HttpUrlBackend {
    pub fn new(url: impl Into<String>) -> Result<Self, BackupError> {
        let client = Client::builder().build()?;
        Ok(Self {
            client,
            url: url.into(),
        })
    }

    pub async fn download(&self) -> Result<Vec<u8>, BackupError> {
        debug!("URL download from {}", self.url);

        let response = self.client.get(&self.url).send().await?;

        match response.status() {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(BackupError::Auth),
            StatusCode::NOT_FOUND => Err(BackupError::NotFound),
            s if !s.is_success() => Err(BackupError::HttpStatus(s)),
            _ => {
                let bytes = response.bytes().await?;
                debug!(
                    "URL download complete from {} ({} bytes)",
                    self.url,
                    bytes.len()
                );
                Ok(bytes.to_vec())
            }
        }
    }
}
