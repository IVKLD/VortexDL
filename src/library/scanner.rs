use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use crate::{
    domain::AudioFormat,
    infra::{
        db::{CachedTrack, TrackCacheReader, TrackCacheRepo},
        system_time_to_secs,
    },
    library::{ARCHIVE_DIR, metadata, types::LibraryTrack},
};

const PARSED_UPDATE_BATCH_SIZE: usize = 256;

fn get_file_timestamps(metadata: &fs::Metadata) -> (u64, u64) {
    let mtime = metadata
        .modified()
        .ok()
        .map(system_time_to_secs)
        .unwrap_or(0);
    let mut created_at = metadata
        .created()
        .ok()
        .map(system_time_to_secs)
        .unwrap_or(0);
    if created_at == 0 {
        created_at = mtime;
    }
    (mtime, created_at)
}

fn insert_track(tracks: &mut HashMap<i64, LibraryTrack>, id: i64, data: LibraryTrack) {
    if tracks
        .get(&id)
        .is_some_and(|existing| !existing.is_archived && data.is_archived)
    {
        return;
    }
    tracks.insert(id, data);
}

fn open_cache_reader(warned: &mut bool) -> Option<TrackCacheReader> {
    match TrackCacheReader::new() {
        Ok(reader) => Some(reader),
        Err(err) => {
            if !*warned {
                tracing::warn!("Failed to open track cache reader: {err}");
                *warned = true;
            }
            None
        }
    }
}

fn flush_updates(pending: &mut Vec<(String, CachedTrack)>) {
    if pending.is_empty() {
        return;
    }
    if let Err(e) = TrackCacheRepo::update_batch_iter(
        pending.iter().map(|(path, cached)| (path.as_str(), cached)),
        std::iter::empty::<&str>(),
    ) {
        tracing::error!("Failed to update track cache batch: {e}");
    }
    pending.clear();
}

fn stale_keys_from_snapshot(initial_keys: &[String], visited: &HashSet<String>) -> Vec<String> {
    initial_keys
        .iter()
        .filter(|key| !visited.contains(*key))
        .cloned()
        .collect()
}

/// What: Scans the local music directory on disk and populates the library track cache.
/// Flow: Runs at application startup and when the user requests a manual library re-index via API.
/// Why:  Reading audio tags on thousands of files is slow. This checks file modification times against
///       the database cache table to skip files that haven't changed since the last scan.
pub async fn scan_directory(base_path: impl AsRef<Path>) -> HashMap<i64, LibraryTrack> {
    let root = base_path.as_ref().to_path_buf();

    tokio::task::spawn_blocking(move || scan_directory_blocking(root))
        .await
        .unwrap_or_default()
}

fn scan_directory_blocking(root: PathBuf) -> HashMap<i64, LibraryTrack> {
    let mut tracks: HashMap<i64, LibraryTrack> = HashMap::new();
    let mut stack = vec![root.clone()];
    let mut visited = HashSet::new();
    let mut pending_updates: Vec<(String, CachedTrack)> = Vec::new();
    let mut cache_read_warned = false;
    let mut reader = open_cache_reader(&mut cache_read_warned);
    let initial_keys = match reader.as_ref() {
        Some(reader) => match reader.keys() {
            Ok(keys) => keys,
            Err(err) => {
                tracing::warn!("Failed to read track cache keys: {err}");
                Vec::new()
            }
        },
        None => Vec::new(),
    };

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }

            if AudioFormat::from_path(&path) == AudioFormat::Unknown {
                continue;
            }

            let Ok(metadata) = entry.metadata() else {
                continue;
            };

            let size = metadata.len();
            let (mtime, created_at) = get_file_timestamps(&metadata);
            let path_str = path.to_string_lossy().into_owned();

            let is_archived = path
                .strip_prefix(&root)
                .map(|rel| rel.iter().any(|c| c == ARCHIVE_DIR))
                .unwrap_or(false);

            let cached_track = reader.as_ref().and_then(|reader| reader.get(&path_str));
            if let Some(cached_track) = cached_track.filter(|c| c.size == size && c.mtime == mtime)
            {
                visited.insert(path_str);
                let data = LibraryTrack::from_cached_owned(path, cached_track, is_archived);
                insert_track(&mut tracks, data.metadata.id, data);
            } else if let Some(new_cached) =
                parse_file_metadata(path.as_path(), size, mtime, created_at)
            {
                visited.insert(path_str.clone());
                let data = LibraryTrack::from_cached_owned(path, new_cached.clone(), is_archived);
                insert_track(&mut tracks, data.metadata.id, data);
                pending_updates.push((path_str, new_cached));

                if pending_updates.len() >= PARSED_UPDATE_BATCH_SIZE {
                    // `update_batch_iter` needs a write transaction, so release the
                    // read snapshot first and take a fresh one after committing.
                    drop(reader);
                    flush_updates(&mut pending_updates);
                    reader = open_cache_reader(&mut cache_read_warned);
                }
            }
        }
    }

    drop(reader);
    let stale_keys = stale_keys_from_snapshot(&initial_keys, &visited);

    if (!pending_updates.is_empty() || !stale_keys.is_empty())
        && let Err(e) = TrackCacheRepo::update_batch_iter(
            pending_updates
                .iter()
                .map(|(path, cached)| (path.as_str(), cached)),
            stale_keys.iter().map(String::as_str),
        )
    {
        tracing::error!("Failed to update track cache batch: {e}");
    }

    tracks
}

fn parse_file_metadata(path: &Path, size: u64, mtime: u64, created_at: u64) -> Option<CachedTrack> {
    let metadata = metadata::extract_track_metadata(path)?;
    Some(CachedTrack {
        metadata,
        created_at,
        size,
        mtime,
    })
}
