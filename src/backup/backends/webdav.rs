use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::{
    Client, Method, StatusCode,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use tracing::debug;

use super::REQUEST_TIMEOUT;
use crate::backup::{WebDavBackupConfig, error::BackupError};

const SNAPSHOT_FILENAME: &str = "state.json";

pub struct WebDavBackend {
    client: Client,
    base_url: String,
    dir_segments: Vec<String>,
    file_url: String,
    auth_header: String,
}

impl WebDavBackend {
    pub fn new(
        base_url: impl AsRef<str>,
        remote_dir: impl AsRef<str>,
        username: impl AsRef<str>,
        password: impl AsRef<str>,
    ) -> Result<Self, BackupError> {
        let client = Client::builder().timeout(REQUEST_TIMEOUT).build()?;

        let credentials = format!("{}:{}", username.as_ref(), password.as_ref());
        let auth_header = format!("Basic {}", STANDARD.encode(credentials.as_bytes()));

        let base_url = base_url.as_ref().trim_end_matches('/').to_string();
        let dir_segments: Vec<String> = remote_dir
            .as_ref()
            .split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();

        let file_url = if dir_segments.is_empty() {
            format!("{base_url}/{SNAPSHOT_FILENAME}")
        } else {
            format!("{base_url}/{}/{SNAPSHOT_FILENAME}", dir_segments.join("/"))
        };

        Ok(Self {
            client,
            base_url,
            dir_segments,
            file_url,
            auth_header,
        })
    }

    pub fn from_config(config: &WebDavBackupConfig) -> Result<Self, BackupError> {
        Self::new(
            config.base_url.as_str(),
            config.remote_dir.to_string_lossy(),
            &config.username,
            &config.password,
        )
    }

    async fn ensure_dir(&self) -> Result<(), BackupError> {
        let mut current = self.base_url.clone();
        for segment in &self.dir_segments {
            current.push('/');
            current.push_str(segment);
            let dir_url = format!("{current}/");

            let response = self
                .client
                .request(Method::from_bytes(b"MKCOL").unwrap(), &dir_url)
                .header(AUTHORIZATION, &self.auth_header)
                .send()
                .await?;

            match response.status() {
                s if s.is_success() => {}
                StatusCode::METHOD_NOT_ALLOWED => {}
                other => return Err(BackupError::from_status(other)),
            }
        }
        Ok(())
    }

    pub async fn upload(&self, data: Vec<u8>) -> Result<(), BackupError> {
        debug!("WebDAV upload to {}", self.file_url);

        self.ensure_dir().await?;

        let response = self
            .client
            .put(&self.file_url)
            .header(AUTHORIZATION, &self.auth_header)
            .header(CONTENT_TYPE, "application/json")
            .body(data)
            .send()
            .await?;

        match response.status() {
            s if s.is_success() => {
                debug!("WebDAV upload complete");
                Ok(())
            }
            other => Err(BackupError::from_status(other)),
        }
    }

    pub async fn download(&self) -> Result<Vec<u8>, BackupError> {
        debug!("WebDAV download from {}", self.file_url);

        let response = self
            .client
            .get(&self.file_url)
            .header(AUTHORIZATION, &self.auth_header)
            .send()
            .await?;

        match response.status() {
            s if s.is_success() => {
                let bytes = response.bytes().await?;
                debug!("WebDAV download complete ({} bytes)", bytes.len());
                Ok(bytes.to_vec())
            }
            other => Err(BackupError::from_status(other)),
        }
    }
}
