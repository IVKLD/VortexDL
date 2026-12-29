use std::time::Duration;

use reqwest::{Client, StatusCode, header::AUTHORIZATION};
use tracing::debug;

use crate::backup::error::BackupError;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub struct HttpUrlBackend {
    client: Client,
    url: String,
    token: Option<String>,
}

impl HttpUrlBackend {
    pub fn new(url: impl Into<String>, token: Option<&str>) -> Result<Self, BackupError> {
        let client = Client::builder().timeout(REQUEST_TIMEOUT).build()?;
        let token = token
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string);
        Ok(Self {
            client,
            url: url.into(),
            token,
        })
    }

    pub async fn download(&self) -> Result<Vec<u8>, BackupError> {
        debug!("URL download from {}", self.url);

        let mut request = self.client.get(&self.url);
        if let Some(token) = &self.token {
            request = request.header(AUTHORIZATION, format!("Bearer {token}"));
        }

        let response = request.send().await?;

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
