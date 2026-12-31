use std::{convert::Infallible, io};

use axum::http::Error as HttpError;
use thiserror::Error;

use crate::providers::ProviderError;

#[derive(Debug, Error)]
pub enum StreamError {
    #[error("Track not found: {0}")]
    TrackNotFound(i64),

    #[error("Unsupported or local music platform for track ID: {0}")]
    UnsupportedPlatform(i64),

    #[error("Waveform is not available for track ID: {0}")]
    WaveformUnavailable(i64),

    #[error(transparent)]
    Provider(#[from] ProviderError),

    #[error("HTTP error: {0}")]
    Http(#[from] HttpError),

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
}

impl From<Infallible> for StreamError {
    fn from(err: Infallible) -> Self {
        match err {}
    }
}
