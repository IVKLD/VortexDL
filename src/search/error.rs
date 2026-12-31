use thiserror::Error;

use crate::providers::ProviderError;

#[derive(Debug, Error)]
pub enum SearchError {
    #[error("Search query cannot be empty")]
    EmptyQuery,

    #[error(transparent)]
    SoundCloud(#[from] soundcloud_rs::Error),

    #[error(transparent)]
    Provider(#[from] ProviderError),
}
