use std::io;

use thiserror::Error;

use crate::{
    cli::CliError,
    devices::DeviceError,
    infra::{DbError, DbInitError},
    library::{LibraryError, sync::LibrarySyncError},
    providers::ProviderError,
};

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    DbInit(#[from] DbInitError),

    #[error(transparent)]
    Db(#[from] DbError),

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error(transparent)]
    Provider(#[from] ProviderError),

    #[error(transparent)]
    Device(#[from] DeviceError),

    #[error(transparent)]
    Library(#[from] LibraryError),

    #[error(transparent)]
    LibrarySync(#[from] LibrarySyncError),

    #[error("Filesystem watcher error: {0}")]
    Watcher(#[from] notify::Error),

    #[error(transparent)]
    Cli(#[from] CliError),
}
