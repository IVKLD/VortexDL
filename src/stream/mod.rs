pub mod cache;
pub mod error;
mod range;
pub mod service;

pub use cache::{CachedStream, StreamCache};
pub use error::StreamError;
pub use range::ByteRange;
use serde::Serialize;
pub use service::StreamService;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveformResponse {
    pub samples: Vec<f32>,
}
