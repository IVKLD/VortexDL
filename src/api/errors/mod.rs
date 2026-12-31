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
impl ApiError {
    pub fn new(status: StatusCode, code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }
    pub fn with_code(mut self, code: ErrorCode) -> Self {
        self.code = code;
        self
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, ErrorCode::BadRequest, msg)
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::InternalError,
            msg,
        )
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, ErrorCode::NotFound, msg)
    }
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::Conflict, msg)
    }
}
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
            SearchError::SoundCloud(e) => e.into(),
            SearchError::Provider(e) => e.into(),
        }
    }
}
impl From<LibraryError> for ApiError {
    fn from(err: LibraryError) -> Self {
        match err {
            LibraryError::Io(e) => e.into(),
            LibraryError::Metadata(e) => Self::internal(e.to_string()),
            LibraryError::Id3(e) => Self::internal(e.to_string()),
            LibraryError::Database(e) => e.into(),
            LibraryError::TaskJoin(e) => Self::internal(e.to_string()),
            LibraryError::TrackNotFound(id) => {
                Self::not_found(format!("Track {id} not found")).with_code(ErrorCode::TrackNotFound)
            }
        }
    }
}
impl From<SettingsError> for ApiError {
    fn from(err: SettingsError) -> Self {
        match err {
            SettingsError::Serialization(e) => Self::bad_request(e.to_string()),
            SettingsError::Database(e) => e.into(),
        }
    }
}
#[cfg(test)]
mod tests {
    use axum::{body::to_bytes, http::StatusCode, response::IntoResponse};

    use super::{ApiError, ErrorCode};
    use crate::providers::ProviderError;

    #[test]
    fn maps_drm_provider_error_to_422_with_code() {
        let err: ApiError = ProviderError::DrmProtected.into();
        assert_eq!(err.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(err.code, ErrorCode::DrmProtected);
        assert!(err.message.contains("DRM-protected"));
        assert_eq!(
            serde_json::to_string(&err.code).expect("code json"),
            "\"DRM_PROTECTED\""
        );
    }

    #[test]
    fn maps_unsupported_provider_errors_to_422_with_distinct_codes() {
        let unsupported_stream: ApiError =
            ProviderError::UnsupportedStream("dash".to_string()).into();
        assert_eq!(unsupported_stream.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(unsupported_stream.code, ErrorCode::UnsupportedStream);
        assert!(unsupported_stream.message.contains("dash"));
        assert_eq!(
            serde_json::to_string(&unsupported_stream.code).expect("code json"),
            "\"UNSUPPORTED_STREAM\""
        );

        let unsupported_encryption: ApiError =
            ProviderError::UnsupportedHlsEncryption("AES-128".to_string()).into();
        assert_eq!(
            unsupported_encryption.status,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            unsupported_encryption.code,
            ErrorCode::UnsupportedEncryption
        );
        assert!(unsupported_encryption.message.contains("AES-128"));
        assert_eq!(
            serde_json::to_string(&unsupported_encryption.code).expect("code json"),
            "\"UNSUPPORTED_ENCRYPTION\""
        );
    }

    #[tokio::test]
    async fn unsupported_encryption_response_contains_json_error_and_code() {
        let response =
            ProviderError::UnsupportedHlsEncryption("AES-128".to_string()).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body bytes");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("json body");
        assert_eq!(json["code"], "UNSUPPORTED_ENCRYPTION");
        assert!(
            json["error"]
                .as_str()
                .is_some_and(|message| message.contains("AES-128"))
        );
    }

    #[tokio::test]
    async fn drm_provider_error_response_contains_json_error_and_code() {
        let response = ProviderError::DrmProtected.into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body bytes");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("json body");
        assert_eq!(json["code"], "DRM_PROTECTED");
        assert!(
            json["error"]
                .as_str()
                .is_some_and(|message| message.contains("DRM-protected"))
        );
    }
}
