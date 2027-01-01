use std::fmt;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    backup::BackupError,
    devices::DeviceError,
    downloader::DownloadError,
    library::{LibraryError, sync::LibrarySyncError},
    providers::ProviderError,
    search::SearchError,
    settings::SettingsError,
    stream::StreamError,
};
mod constructors;
mod conversions;
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InternalError,
    DatabaseError,
    IoError,
    DeviceError,
    NetworkError,
    SoundCloudError,
    BadRequest,
    NotFound,
    TrackNotFound,
    DrmProtected,
    UnsupportedStream,
    UnsupportedEncryption,
    Conflict,
    AlreadyProcessing,
}
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: ErrorCode,
    pub message: String,
}
impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ApiError {}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Json(json!({
            "error": self.message,
            "code": self.code
        }));
        (self.status, body).into_response()
    }
}
macro_rules! impl_api_error_response {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl IntoResponse for $ty {
                fn into_response(self) -> Response {
                    ApiError::from(self).into_response()
                }
            }
        )+
    };
}
impl_api_error_response!(
    StreamError,
    SearchError,
    DeviceError,
    LibraryError,
    LibrarySyncError,
    ProviderError,
    SettingsError,
    BackupError,
    DownloadError,
);
impl From<LibrarySyncError> for ApiError {
    fn from(err: LibrarySyncError) -> Self {
        match err {
            LibrarySyncError::Device(e) => Self::from(e),
            LibrarySyncError::NotConfigured
            | LibrarySyncError::UnsafePath(_)
            | LibrarySyncError::InvalidManifest(_)
            | LibrarySyncError::HostKeyUnknown { .. }
            | LibrarySyncError::HostKeyMismatch { .. }
            | LibrarySyncError::SshKeyMissing
            | LibrarySyncError::SshKeygenFailed(_)
            | LibrarySyncError::SshKeyscanFailed(_)
            | LibrarySyncError::InvalidRemoteUrl(_) => Self::bad_request(err.to_string()),
            other => Self::internal(other.to_string()),
        }
    }
}
impl From<SearchError> for ApiError {
    fn from(err: SearchError) -> Self {
        match err {
            SearchError::EmptyQuery => Self::bad_request("Search query cannot be empty"),
            SearchError::Provider(e) => e.into(),
            other => Self::bad_request(other.to_string()),
        }
    }
}
impl From<LibraryError> for ApiError {
    fn from(err: LibraryError) -> Self {
        match err {
            LibraryError::Io(e) => Self::internal(e.to_string()),
            LibraryError::Metadata(e) => Self::internal(e.to_string()),
            LibraryError::Database(e) => e.into(),
            LibraryError::TaskJoin(e) => Self::internal(e.to_string()),
        }
    }
}
impl From<SettingsError> for ApiError {
    fn from(err: SettingsError) -> Self {
        match err {
            SettingsError::Serialization(e) => Self::bad_request(e.to_string()),
            SettingsError::Validation(message) => Self::bad_request(message),
            SettingsError::Database(e) => e.into(),
        }
    }
}
#[cfg(test)]
mod tests;
