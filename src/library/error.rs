use thiserror::Error;

use crate::{infra::DbError, library::metadata::MetadataError};

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error(transparent)]
    Metadata(#[from] MetadataError),

    #[error(transparent)]
    Database(#[from] DbError),

    #[error("Background task error: {0}")]
    TaskJoin(#[from] tokio::task::JoinError),

    #[error("Track not found: {0}")]
    TrackNotFound(i64),
}
