use std::io;

use reqwest::StatusCode;
use thiserror::Error;

use crate::{infra::DbError, settings::SettingsError};

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Authentication failed: invalid credentials or unauthorized")]
    Auth,

    #[error("Remote resource not found")]
    NotFound,

    #[error("HTTP error: status {0}")]
    HttpStatus(reqwest::StatusCode),

    #[error("File system error: {0}")]
    FileSystem(#[from] io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error(transparent)]
    Database(#[from] DbError),

    #[error(transparent)]
    Settings(#[from] SettingsError),

    #[error("Backup file must have a .json extension")]
    InvalidExtension,

    #[error("Path traversal is not permitted")]
    PathTraversal,

    #[error("Invalid WebDAV URL: {0}")]
    InvalidUrl(String),

    #[error("This backup backend does not support upload")]
    UploadNotSupported,
}

impl BackupError {
    pub fn from_status(status: StatusCode) -> Self {
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Self::Auth,
            StatusCode::NOT_FOUND => Self::NotFound,
            other => Self::HttpStatus(other),
        }
    }
}
