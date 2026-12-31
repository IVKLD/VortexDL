mod error;
mod id3;
mod read;
mod tags;
mod write;

pub use error::MetadataError;
pub use read::extract_track_metadata;
pub use write::{SaveTrackArgs, save_track_info};
