use axum::response::{IntoResponse, Response};
use thiserror::Error;

use crate::{api::errors::ApiError, infra::DbError};

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error(transparent)]
    Database(#[from] DbError),
}

impl IntoResponse for SettingsError {
    fn into_response(self) -> Response {
        ApiError::from(self).into_response()
    }
}
