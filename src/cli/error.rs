use thiserror::Error;

use crate::{downloader::DownloadError, settings::SettingsError};

#[derive(Debug, Error)]
pub enum CliError {
    #[error(transparent)]
    Settings(#[from] SettingsError),

    #[error(transparent)]
    Download(#[from] DownloadError),
}
