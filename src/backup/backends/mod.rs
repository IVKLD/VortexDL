use std::time::Duration;

mod http_url;
mod local;
mod webdav;

pub use http_url::HttpUrlBackend;
pub use local::LocalBackend;
pub use webdav::WebDavBackend;

pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
