use std::io;

use thiserror::Error;

use crate::{infra::DbError, library::metadata::MetadataError};

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error(transparent)]
    Metadata(#[from] MetadataError),

    #[error("ID3 metadata error: {0}")]
    Id3(#[from] id3::Error),

    #[error(transparent)]
    Database(#[from] DbError),

    #[error("Background task error: {0}")]
    TaskJoin(#[from] tokio::task::JoinError),

    #[error("Track not found: {0}")]
    TrackNotFound(i64),
}
