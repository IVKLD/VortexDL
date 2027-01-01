use thiserror::Error;

use crate::providers::ProviderError;

#[derive(Debug, Error)]
pub enum SearchError {
    #[error("Search query cannot be empty")]
    EmptyQuery,

    #[error("Unsupported playlist platform: {0}")]
    UnsupportedPlatform(String),

    #[error("Playlist ID cannot be empty")]
    InvalidPlaylistId,

    #[error(transparent)]
    Provider(#[from] ProviderError),
}
