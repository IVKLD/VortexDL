use thiserror::Error;

use crate::providers::ProviderError;

#[derive(Debug, Error)]
pub enum SearchError {
    #[error("Search query cannot be empty")]
    EmptyQuery,

    #[error(transparent)]
    Provider(#[from] ProviderError),
}
