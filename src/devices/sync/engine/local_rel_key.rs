use crate::{domain, library::LibraryTrack};

pub(super) fn local_rel_key(track: &LibraryTrack) -> Option<String> {
    let name = track.path.file_name().and_then(|f| f.to_str())?;
    let artist_dir = domain::clean_filename(&track.metadata.artist);
    Some(format!("{artist_dir}/{name}").to_lowercase())
}
