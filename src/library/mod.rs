mod error;
mod index;
mod metadata;
mod scanner;
mod service;
pub mod sync;
mod types;

pub use error::LibraryError;
pub use index::Library;
pub use service::{LibraryService, RegisterDownloadedTrackArgs};
pub use types::{LibraryStats, LibraryTrack};

pub const ARCHIVE_DIR: &str = ".archive";
