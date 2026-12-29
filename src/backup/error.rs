use std::io;

use axum::response::{IntoResponse, Response};
use thiserror::Error;

use crate::{api::errors::ApiError, infra::DbError, settings::SettingsError};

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

    #[error("This backup backend does not support upload")]
    UploadNotSupported,
}

impl IntoResponse for BackupError {
    fn into_response(self) -> Response {
        ApiError::from(self).into_response()
    }
}
