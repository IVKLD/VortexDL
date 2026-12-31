use std::{fmt::Display, io};

use axum::http::{Error as HttpError, StatusCode};
use reqwest::Error as ReqwestError;
use soundcloud_rs::Error as SoundCloudError;
use yt_audio_downloader::YoutubeAudioError;

use super::{ApiError, ErrorCode};
use crate::{
    backup::BackupError, devices::DeviceError, downloader::DownloadError, infra::DbError,
    providers::ProviderError, stream::StreamError,
};

fn upstream_status(code: u16) -> ApiError {
    ApiError::new(
        StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY),
        ErrorCode::NetworkError,
        format!("Upstream returned HTTP {code}"),
    )
}

fn unprocessable_error(code: ErrorCode, err: &impl Display) -> ApiError {
    ApiError::unprocessable(code, err.to_string())
}

impl From<DbError> for ApiError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Database(e) => {
                Self::internal_with_code(ErrorCode::DatabaseError, e.to_string())
            }
            DbError::Serialization(e) => Self::bad_request(e.to_string()),
        }
    }
}

impl From<io::Error> for ApiError {
    fn from(err: io::Error) -> Self {
        Self::internal_with_code(ErrorCode::IoError, err.to_string())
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
        Self::bad_gateway(ErrorCode::NetworkError, err.to_string())
    }
}

impl From<SoundCloudError> for ApiError {
    fn from(err: SoundCloudError) -> Self {
        match err {
            SoundCloudError::DrmProtected => ProviderError::DrmProtected.into(),
            SoundCloudError::UnsupportedHlsEncryption(method) => {
                ProviderError::UnsupportedHlsEncryption(method).into()
            }
            SoundCloudError::UpstreamStatus(code) => upstream_status(code),
            e @ (SoundCloudError::HlsStreamExpired | SoundCloudError::EmptyHlsPlaylist) => {
                Self::bad_gateway(ErrorCode::NetworkError, e.to_string())
            }
            other => Self::bad_gateway(ErrorCode::SoundCloudError, other.to_string()),
        }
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
            ProviderError::UnsupportedPlatform(url) => Self::bad_request(format!(
                "Unsupported music URL: '{url}'. Supported platforms: SoundCloud and YouTube."
            )),
            ProviderError::NotAPlaylist(url) => {
                Self::bad_request(format!("URL is not a playlist: '{url}'"))
            }
            ProviderError::NoFallbackProxies
            | ProviderError::AllProxiesFailed
            | ProviderError::ProxyLimiterClosed(_)
            | ProviderError::ProxyTask(_) => {
                Self::bad_gateway(ErrorCode::NetworkError, err.to_string())
            }
            e @ ProviderError::DrmProtected => unprocessable_error(ErrorCode::DrmProtected, &e),
            e @ ProviderError::UnsupportedStream(_) => {
                unprocessable_error(ErrorCode::UnsupportedStream, &e)
            }
            e @ ProviderError::UnsupportedHlsEncryption(_) => {
                unprocessable_error(ErrorCode::UnsupportedEncryption, &e)
            }
            ProviderError::AudioVerify(e) => {
                Self::bad_gateway(ErrorCode::NetworkError, e.to_string())
            }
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
            DownloadError::Device(e) => e.into(),
        }
    }
}

impl From<DeviceError> for ApiError {
    fn from(err: DeviceError) -> Self {
        match err {
            DeviceError::AlreadyInProgress => Self::conflict("Device is currently syncing")
                .with_code(ErrorCode::AlreadyProcessing),
            DeviceError::NotAvailable => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::DeviceError,
                "ADB binary not found in PATH",
            ),
            DeviceError::AdbDisabled | DeviceError::NotConfigured => {
                Self::bad_request(err.to_string())
            }
            DeviceError::NoConnectedPlayer => Self::conflict(err.to_string()),
            _ => Self::internal_with_code(ErrorCode::DeviceError, err.to_string()),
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
