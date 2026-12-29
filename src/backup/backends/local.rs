use std::path::{Component, PathBuf};

use tracing::debug;

use crate::backup::error::BackupError;

pub struct LocalBackend {
    remote_path: PathBuf,
}

impl LocalBackend {
    pub fn new(remote_path: impl Into<PathBuf>) -> Self {
        Self {
            remote_path: remote_path.into(),
        }
    }

    fn validate_path(&self) -> Result<(), BackupError> {
        if self.remote_path.extension().and_then(|s| s.to_str()) != Some("json") {
            return Err(BackupError::InvalidExtension);
        }
        if self
            .remote_path
            .components()
            .any(|c| matches!(c, Component::ParentDir))
        {
            return Err(BackupError::PathTraversal);
        }
        Ok(())
    }

    pub async fn upload(&self, data: Vec<u8>) -> Result<(), BackupError> {
        self.validate_path()?;
        debug!("Local upload: {}", self.remote_path.display());

        if let Some(parent) = self.remote_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        tokio::fs::write(&self.remote_path, data).await?;
        debug!("Local upload complete");
        Ok(())
    }

    pub async fn download(&self) -> Result<Vec<u8>, BackupError> {
        self.validate_path()?;
        debug!("Local download: {}", self.remote_path.display());

        if !self.remote_path.exists() {
            return Err(BackupError::NotFound);
        }

        let bytes = tokio::fs::read(&self.remote_path).await?;
        debug!("Local download complete ({} bytes)", bytes.len());
        Ok(bytes)
    }
}
