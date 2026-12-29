use std::{convert::Infallible, fmt, io};

use axum::{
    Json,
    http::{Error as HttpError, StatusCode},
    response::{IntoResponse, Response},
};
use reqwest::Error as ReqwestError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use soundcloud_rs::Error as SoundCloudError;
use yt_audio_downloader::YoutubeAudioError;

use crate::{
    backup::BackupError, devices::DeviceError, downloader::DownloadError, infra::DbError,
    library::LibraryError, providers::ProviderError, search::SearchError, settings::SettingsError,
    stream::StreamError,
};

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

impl From<DbError> for ApiError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Database(e) => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::DatabaseError,
                e.to_string(),
            ),
            DbError::Serialization(e) => Self::bad_request(e.to_string()),
        }
    }
}

impl From<io::Error> for ApiError {
    fn from(err: io::Error) -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::IoError,
            err.to_string(),
        )
    }
}

impl From<ReqwestError> for ApiError {
    fn from(err: ReqwestError) -> Self {
        let status = if err.is_timeout() {
            StatusCode::GATEWAY_TIMEOUT
        } else if err.is_connect() {
            StatusCode::BAD_GATEWAY
        } else {
            err.status().unwrap_or(StatusCode::BAD_GATEWAY)
        };
        Self::new(status, ErrorCode::NetworkError, err.to_string())
    }
}

impl From<YoutubeAudioError> for ApiError {
    fn from(err: YoutubeAudioError) -> Self {
        Self::new(
            StatusCode::BAD_GATEWAY,
            ErrorCode::NetworkError,
            err.to_string(),
        )
    }
}

impl From<SoundCloudError> for ApiError {
    fn from(err: SoundCloudError) -> Self {
        Self::new(
            StatusCode::BAD_GATEWAY,
            ErrorCode::SoundCloudError,
            err.to_string(),
        )
    }
}

impl From<HttpError> for ApiError {
    fn from(err: HttpError) -> Self {
        Self::internal(err.to_string())
    }
}

impl From<ProviderError> for ApiError {
    fn from(err: ProviderError) -> Self {
        match err {
            ProviderError::SoundCloud(e) => e.into(),
            ProviderError::YouTube(e) => e.into(),
            ProviderError::Network(e) => e.into(),
            ProviderError::Io(e) => e.into(),
            ProviderError::UrlParse(e) => Self::bad_request(e.to_string()),
            ProviderError::UpstreamStatus(code) => Self::new(
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY),
                ErrorCode::NetworkError,
                format!("Upstream returned HTTP {code}"),
            ),
            ProviderError::UnsupportedPlatform(url) => Self::bad_request(format!(
                "Unsupported music URL: '{url}'. Supported platforms: SoundCloud and YouTube."
            )),
            ProviderError::NotAPlaylist(url) => {
                Self::bad_request(format!("URL is not a playlist: '{url}'"))
            }
            ProviderError::EmptyHlsPlaylist
            | ProviderError::HlsStreamExpired
            | ProviderError::NoFallbackProxies
            | ProviderError::AllProxiesFailed
            | ProviderError::ProxyLimiterClosed(_)
            | ProviderError::ProxyTask(_) => Self::new(
                StatusCode::BAD_GATEWAY,
                ErrorCode::NetworkError,
                err.to_string(),
            ),
            e @ ProviderError::DrmProtected => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::DrmProtected,
                e.to_string(),
            ),
            e @ ProviderError::UnsupportedStream(_) => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::UnsupportedStream,
                e.to_string(),
            ),
            e @ ProviderError::UnsupportedHlsEncryption(_) => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::UnsupportedEncryption,
                e.to_string(),
            ),
            ProviderError::AudioVerify(e) => Self::new(
                StatusCode::BAD_GATEWAY,
                ErrorCode::NetworkError,
                e.to_string(),
            ),
            ProviderError::Http(e) => e.into(),
            ProviderError::Settings(e) => e.into(),
        }
    }
}

impl From<DownloadError> for ApiError {
    fn from(err: DownloadError) -> Self {
        match err {
            DownloadError::Provider(e) => e.into(),
            DownloadError::Library(e) => e.into(),
            DownloadError::Io(e) => e.into(),
            DownloadError::AlreadyProcessing => {
                Self::conflict(err.to_string()).with_code(ErrorCode::AlreadyProcessing)
            }
            DownloadError::LocalTrack { .. } => Self::bad_request(err.to_string()),
        }
    }
}

impl From<DeviceError> for ApiError {
    fn from(err: DeviceError) -> Self {
        match err {
            DeviceError::AlreadyInProgress => Self::new(
                StatusCode::CONFLICT,
                ErrorCode::AlreadyProcessing,
                "Device is currently syncing",
            ),
            DeviceError::NotAvailable => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::DeviceError,
                "ADB binary not found in PATH",
            ),
            DeviceError::AdbDisabled | DeviceError::NotConfigured => {
                Self::bad_request(err.to_string())
            }
            DeviceError::AdbSpawn { .. }
            | DeviceError::AdbCommandFailed { .. }
            | DeviceError::AdbConnect { .. }
            | DeviceError::AdbIo { .. }
            | DeviceError::AdbServerFail(_)
            | DeviceError::AdbUnexpectedStatus(_)
            | DeviceError::AdbInvalidUtf8(_)
            | DeviceError::AdbInvalidLength { .. }
            | DeviceError::FinalizeFailed { .. }
            | DeviceError::PushFailed { .. }
            | DeviceError::LibrarySyncFailed(_) => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::DeviceError,
                err.to_string(),
            ),
        }
    }
}

impl From<BackupError> for ApiError {
    fn from(err: BackupError) -> Self {
        match err {
            BackupError::Auth => Self::new(
                StatusCode::UNAUTHORIZED,
                ErrorCode::InternalError,
                err.to_string(),
            ),
            BackupError::NotFound => Self::not_found(err.to_string()),
            BackupError::HttpStatus(status) => {
                Self::new(status, ErrorCode::NetworkError, err.to_string())
            }
            BackupError::Network(e) => e.into(),
            BackupError::FileSystem(e) => e.into(),
            BackupError::Database(e) => e.into(),
            BackupError::Settings(e) => e.into(),
            BackupError::Serialization(e) => Self::bad_request(e.to_string()),
            BackupError::InvalidExtension | BackupError::PathTraversal => {
                Self::bad_request(err.to_string())
            }
            BackupError::UploadNotSupported => Self::new(
                StatusCode::METHOD_NOT_ALLOWED,
                ErrorCode::BadRequest,
                err.to_string(),
            ),
        }
    }
}

impl From<StreamError> for ApiError {
    fn from(err: StreamError) -> Self {
        match err {
            StreamError::TrackNotFound(id) => {
                Self::not_found(format!("Track {id} not found")).with_code(ErrorCode::TrackNotFound)
            }
            StreamError::UnsupportedPlatform(id) => Self::bad_request(format!(
                "Unsupported or local music platform for track ID: {id}"
            )),
            StreamError::WaveformUnavailable(id) => {
                Self::not_found(format!("Waveform is not available for track ID: {id}"))
            }
            StreamError::Provider(e) => e.into(),
            StreamError::Http(e) => e.into(),
            StreamError::Io(e) => e.into(),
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

impl From<Infallible> for ApiError {
    fn from(err: Infallible) -> Self {
        match err {}
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::to_bytes, http::StatusCode, response::IntoResponse};

    use super::{ApiError, ErrorCode, ProviderError};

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
