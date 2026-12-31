mod cache;
mod error;
mod service;

pub use cache::{CachedStream, StreamCache};
pub use error::StreamError;
use serde::Serialize;
pub use service::StreamService;
pub use soundcloud_rs::ByteRange;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveformResponse {
    pub samples: Vec<f32>,
}
