mod error;
mod proxy_config;
mod resolved_playlist;
pub mod soundcloud;
pub mod youtube;

use std::sync::Arc;

pub use error::ProviderError;
pub use resolved_playlist::ResolvedPlaylist;
pub use soundcloud::SoundCloudProvider;
pub use youtube::YouTubeProvider;

pub type ProgressCallback = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;
