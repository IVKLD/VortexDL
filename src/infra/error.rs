use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbInitError {
    #[error("I/O error while preparing database directory: {0}")]
    Io(#[from] io::Error),

    #[error("Failed to open database: {0}")]
    Open(#[from] redb::DatabaseError),

    #[error("Database already initialized")]
    AlreadyInitialized,
}

#[derive(Debug, Error)]
pub enum DbError {
    #[error("Database error: {0}")]
    Database(#[from] redb::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

impl From<redb::TransactionError> for DbError {
    fn from(err: redb::TransactionError) -> Self {
        Self::Database(err.into())
    }
}

impl From<redb::TableError> for DbError {
    fn from(err: redb::TableError) -> Self {
        Self::Database(err.into())
    }
}

impl From<redb::StorageError> for DbError {
    fn from(err: redb::StorageError) -> Self {
        Self::Database(err.into())
    }
}

impl From<redb::CommitError> for DbError {
    fn from(err: redb::CommitError) -> Self {
        Self::Database(err.into())
    }
}

#[derive(Debug, Error)]
pub enum AudioVerifyError {
    #[error("I/O error during audio verification: {0}")]
    Io(#[from] io::Error),

    #[error("Audio file too small: {actual} bytes (minimum {min} bytes)")]
    TooSmall { actual: u64, min: u64 },

    #[error("Integrity check failed: expected {expected} bytes, got on disk {actual}")]
    SizeMismatch { expected: u64, actual: u64 },

    #[error("Audio integrity check failed: file is corrupted or truncated")]
    CorruptedOrTruncated,
}
