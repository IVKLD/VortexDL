use std::io;

use axum::response::{IntoResponse, Response};
use thiserror::Error;

use crate::{api::errors::ApiError, devices::DeviceError, infra::DbError};

#[derive(Debug, Error)]
pub enum LibrarySyncError {
    #[error(transparent)]
    Database(#[from] DbError),

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Library sync is not configured: set repository URL in settings")]
    NotConfigured,

    #[error("git command failed ({args}): {stderr}")]
    GitCommand { args: String, stderr: String },

    #[error(
        "SSH host {host}:{port} is not trusted yet. Open Settings → Library Sync and click Test connection to verify its fingerprint first."
    )]
    HostKeyUnknown { host: String, port: u16 },

    #[error(
        "SSH host key mismatch for {host}:{port}: trusted {expected}, server offered {actual}. Verify the server and replace the trusted key explicitly."
    )]
    HostKeyMismatch {
        host: String,
        port: u16,
        expected: String,
        actual: String,
    },

    #[error(
        "SSH key has not been generated yet. Generate a key in Settings → Library Sync and add its public part to your Git server."
    )]
    SshKeyMissing,

    #[error("Failed to generate SSH key: {0}")]
    SshKeygenFailed(String),

    #[error("Failed to scan SSH host keys: {0}")]
    SshKeyscanFailed(String),

    #[error("Invalid remote repository URL: {0}")]
    InvalidRemoteUrl(String),

    #[error("Remote library manifest is invalid: {0}")]
    InvalidManifest(String),

    #[error("Unsafe track path in manifest: {0}")]
    UnsafePath(String),

    #[error("Track file is missing locally: {0}")]
    MissingLocalFile(String),

    #[error("Track file is missing remotely: {0}")]
    MissingRemoteFile(String),

    #[error(transparent)]
    Device(#[from] DeviceError),
}

impl From<LibrarySyncError> for ApiError {
    fn from(err: LibrarySyncError) -> Self {
        match err {
            LibrarySyncError::NotConfigured
            | LibrarySyncError::UnsafePath(_)
            | LibrarySyncError::InvalidManifest(_)
            | LibrarySyncError::HostKeyUnknown { .. }
            | LibrarySyncError::HostKeyMismatch { .. }
            | LibrarySyncError::SshKeyMissing
            | LibrarySyncError::SshKeygenFailed(_)
            | LibrarySyncError::SshKeyscanFailed(_)
            | LibrarySyncError::InvalidRemoteUrl(_) => ApiError::bad_request(err.to_string()),
            LibrarySyncError::Device(e) => ApiError::from(e),
            other => ApiError::internal(other.to_string()),
        }
    }
}

impl IntoResponse for LibrarySyncError {
    fn into_response(self) -> Response {
        ApiError::from(self).into_response()
    }
}
