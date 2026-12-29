use std::io;

use axum::response::{IntoResponse, Response};
use thiserror::Error;

use crate::{api::errors::ApiError, infra::AudioVerifyError, settings::SettingsError};

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("SoundCloud error: {0}")]
    SoundCloud(#[from] soundcloud_rs::Error),

    #[error("YouTube error: {0}")]
    YouTube(#[from] yt_audio_downloader::YoutubeAudioError),

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Invalid URL: {0}")]
    UrlParse(#[from] url::ParseError),

    #[error("Upstream returned HTTP {0}")]
    UpstreamStatus(u16),

    #[error("Unsupported music URL: '{0}'. Supported platforms: SoundCloud and YouTube.")]
    UnsupportedPlatform(String),

    #[error("URL is not a playlist: '{0}'")]
    NotAPlaylist(String),

    #[error("HTTP error: {0}")]
    Http(#[from] axum::http::Error),

    #[error("HLS playlist contains no media segments")]
    EmptyHlsPlaylist,

    #[error("HLS stream expired")]
    HlsStreamExpired,

    #[error("Track is DRM-protected and cannot be played")]
    DrmProtected,

    #[error("Unsupported stream: {0}")]
    UnsupportedStream(String),

    #[error("Unsupported HLS encryption method: {0}")]
    UnsupportedHlsEncryption(String),

    #[error("No fallback proxies configured")]
    NoFallbackProxies,

    #[error("All fallback proxies failed")]
    AllProxiesFailed,

    #[error("Proxy concurrency limiter closed: {0}")]
    ProxyLimiterClosed(#[from] tokio::sync::AcquireError),

    #[error("Proxy task failed: {0}")]
    ProxyTask(#[from] tokio::task::JoinError),

    #[error(transparent)]
    AudioVerify(#[from] AudioVerifyError),

    #[error(transparent)]
    Settings(#[from] SettingsError),
}

impl IntoResponse for ProviderError {
    fn into_response(self) -> Response {
        ApiError::from(self).into_response()
    }
}
