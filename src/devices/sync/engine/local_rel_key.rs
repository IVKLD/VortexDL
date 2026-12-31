use std::{
    collections::HashSet,
    path::{Component, Path, PathBuf},
};

use crate::{
    domain,
    library::{LibraryTrack, sync::canonical_rel_path},
};

pub(super) fn normalize_rel_key(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str()?.to_lowercase()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub(super) fn local_rel_keys(track: &LibraryTrack, root: &Path) -> HashSet<String> {
    let mut keys = HashSet::new();
    if let Some(key) = track
        .path
        .strip_prefix(root)
        .ok()
        .and_then(normalize_rel_key)
    {
        keys.insert(key);
    }
    let canonical = canonical_rel_path(&track.metadata.artist, &track.metadata.title, &track.path);
    if let Some(key) = normalize_rel_key(Path::new(&canonical)) {
        keys.insert(key);
    }
    let artist = domain::clean_filename(&track.metadata.artist);
    let title = domain::clean_filename(&track.metadata.title);
    if !artist.is_empty() && !title.is_empty() {
        let ext = track
            .path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_else(|| "mp3".to_string());
        let flat = format!("{artist} - {title}.{ext}");
        if let Some(key) = normalize_rel_key(Path::new(&flat)) {
            keys.insert(key);
        }
    }
    keys
}

pub(super) fn remote_rel_keys(rel: &str, target_rel: &Path) -> HashSet<String> {
    let mut keys = HashSet::new();
    if let Some(key) = normalize_rel_key(Path::new(rel)) {
        keys.insert(key);
    }
    if let Some(key) = normalize_rel_key(target_rel) {
        keys.insert(key);
    }
    keys
}

pub(super) fn plan_remote_entries(
    audio_remote: Vec<(String, String)>,
    local_tracks: &[LibraryTrack],
    local_key_sets: &[HashSet<String>],
    output_dir: &Path,
) -> Vec<(String, PathBuf, HashSet<String>)> {
    let mut entries = Vec::new();
    let mut used_flat_names = HashSet::new();
    for (rel, filename) in audio_remote {
        let path = Path::new(&rel);
        let filename_lower = filename.to_lowercase();
        let rel_key = normalize_rel_key(path).unwrap_or_else(|| filename_lower.clone());
        let local_conflict = local_tracks
            .iter()
            .zip(local_key_sets.iter())
            .any(|(track, keys)| {
                let is_root_file = track
                    .path
                    .strip_prefix(output_dir)
                    .ok()
                    .is_some_and(|p| p.components().count() == 1);
                let same_name = track
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_lowercase() == filename_lower);
                is_root_file && same_name && !keys.contains(&rel_key)
            });
        let first_flat = used_flat_names.insert(filename_lower);
        let target_rel = if first_flat && !local_conflict {
            PathBuf::from(&filename)
        } else {
            let parent = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            PathBuf::from(domain::clean_filename(parent)).join(&filename)
        };
        let keys = remote_rel_keys(&rel, &target_rel);
        entries.push((rel, target_rel, keys));
    }
    entries
}
