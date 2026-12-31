pub mod error;
pub mod soundcloud;
pub mod youtube;

use std::sync::Arc;

pub use error::ProviderError;
pub use soundcloud::SoundCloudProvider;
pub use youtube::YouTubeProvider;

pub type ProgressCallback = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;
