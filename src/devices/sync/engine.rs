use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};
use utoipa::ToSchema;

use crate::{
    devices::{
        error::DeviceError,
        files,
        registry::{self, SyncGuard},
    },
    domain::{self, AudioFormat},
    infra::FileService,
    library::{LibraryService, LibraryTrack},
    settings::SettingsManager,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct PullSyncResult {
    pub pulled: u64,
    pub deleted: u64,
    pub failed: u64,
}

struct PushTask {
    rel_path: String,
    artist_dir: String,
    local_path: PathBuf,
}

struct SyncDiff {
    to_push: Vec<PushTask>,
    to_delete: Vec<String>,
}

fn diff_local_and_remote(tracks: &[LibraryTrack], remote_files: &HashSet<String>) -> SyncDiff {
    let mut local_paths_lower = HashSet::new();
    let mut to_push = Vec::new();

    let mut remote_lower = HashSet::new();
    for rf in remote_files {
        remote_lower.insert(rf.to_lowercase());
    }

    for track in tracks {
        if track.is_archived {
            continue;
        }
        let Some(name) = track.path.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        let artist_dir = domain::clean_filename(&track.metadata.artist);
        let rel = format!("{artist_dir}/{name}");
        local_paths_lower.insert(rel.to_lowercase());

        if !remote_lower.contains(&rel.to_lowercase()) {
            to_push.push(PushTask {
                rel_path: rel,
                artist_dir,
                local_path: track.path.clone(),
            });
        }
    }

    let to_delete = remote_files
        .iter()
        .filter(|f| !local_paths_lower.contains(&f.to_lowercase()))
        .cloned()
        .collect();

    SyncDiff { to_push, to_delete }
}

pub async fn sync_device(
    device: &str,
    remote_dir: &str,
    library: LibraryService,
    force: bool,
) -> Result<(), DeviceError> {
    if !force
        && registry::get_last_sync_time(device)
            .is_some_and(|last_sync| last_sync.elapsed() < Duration::from_secs(10))
    {
        return Ok(());
    }

    let _guard = if force {
        SyncGuard::acquire(device).await
    } else {
        match SyncGuard::try_acquire(device) {
            Some(g) => g,
            None => return Ok(()),
        }
    };

    files::ensure_dir(device, remote_dir).await?;

    let remote_files = files::list_files(device, remote_dir).await?;

    let diff = {
        let tracks = library.active_tracks().await;
        if tracks.is_empty() {
            return Ok(());
        }
        diff_local_and_remote(&tracks, &remote_files)
    };

    if diff.to_push.is_empty() && diff.to_delete.is_empty() {
        info!("[{device}] Sync not needed, no changes");
        registry::update_last_sync_time(device);
        return Ok(());
    }

    info!("[{device}] Syncing ADB device -> {remote_dir}");

    if !diff.to_push.is_empty() {
        info!("[{device}] Pushing {} tracks", diff.to_push.len());
        push_tracks(device, remote_dir, diff.to_push).await?;
        let _ = files::sync_device_fs(device).await;
    }

    if !diff.to_delete.is_empty() {
        info!(
            "[{device}] Removing {} orphaned tracks",
            diff.to_delete.len()
        );
        delete_tracks(device, remote_dir, &diff.to_delete).await;
        let _ = files::sync_device_fs(device).await;
    }

    files::sync_device_fs(device).await?;
    registry::update_last_sync_time(device);
    info!("[{device}] Sync complete");

    Ok(())
}

async fn push_tracks(
    device: &str,
    remote_dir: &str,
    tracks: Vec<PushTask>,
) -> Result<(), DeviceError> {
    let (mut pushed, mut failed) = (0u64, 0u64);

    for task in &tracks {
        let Some(local) = task.local_path.to_str() else {
            warn!("Invalid path: {}", task.local_path.display());
            failed += 1;
            continue;
        };

        let parent = format!("{remote_dir}/{}", task.artist_dir);
        if let Err(e) = files::ensure_dir(device, &parent).await {
            error!("mkdir {parent}: {e}");
            failed += 1;
            continue;
        };

        let remote = format!("{remote_dir}/{}", task.rel_path);

        match files::push_atomic(device, local, &remote).await {
            Ok(()) => {
                pushed += 1;
            }
            Err(e) => {
                failed += 1;
                error!("push {}: {e}", task.rel_path);
            }
        }
    }

    if failed > 0 {
        warn!("Track push completed with failures (pushed: {pushed}, failed: {failed})");
        return Err(DeviceError::PushFailed { failed });
    } else {
        info!("Track push completed successfully ({pushed} tracks)");
    }
    Ok(())
}

async fn delete_tracks(device: &str, remote_dir: &str, paths: &[String]) {
    let mut parents_to_clean = HashSet::new();

    for rel in paths {
        let remote = format!("{remote_dir}/{rel}");

        match files::delete_file(device, &remote).await {
            Ok(()) => {
                info!("Deleted file: {rel}");
                if let Some((parent, _)) = rel.split_once('/') {
                    parents_to_clean.insert(parent.to_string());
                }
            }
            Err(e) => warn!("Failed to delete file {rel}: {e}"),
        }
    }

    for parent in parents_to_clean {
        let _ = files::delete_dir(device, &format!("{remote_dir}/{parent}")).await;
    }
}

pub async fn pull_from_device(
    device: &str,
    remote_dir: &str,
    library: LibraryService,
    settings: SettingsManager,
    mirror: bool,
) -> Result<PullSyncResult, DeviceError> {
    let _guard = SyncGuard::acquire(device).await;
    let _pull_guard = registry::PullGuard::acquire();

    let remote_files = files::list_files(device, remote_dir).await?;
    let mut remote_entries: Vec<(String, PathBuf)> = Vec::new();
    let mut used_flat_names: HashSet<String> = HashSet::new();
    let mut remote_rel_lower: HashSet<String> = HashSet::new();

    let mut sorted_remote: Vec<String> = remote_files.into_iter().collect();
    sorted_remote.sort();

    for rel in sorted_remote {
        let path = Path::new(&rel);
        if AudioFormat::from_path(path) == AudioFormat::Unknown {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|f| f.to_str()) else {
            continue;
        };

        // Keep normal flat layout unless two artists share the exact same filename,
        // in which case nest under the artist folder to preserve the original filename
        // and avoid creating duplicate files on a subsequent PC -> Player push.
        let target_rel = if used_flat_names.insert(filename.to_lowercase()) {
            PathBuf::from(filename)
        } else {
            let parent = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            PathBuf::from(domain::clean_filename(parent)).join(filename)
        };

        remote_rel_lower.insert(rel.to_lowercase());
        remote_entries.push((rel, target_rel));
    }

    if remote_entries.is_empty() && mirror {
        warn!(
            "[{device}] Remote directory {remote_dir} has no audio files; refusing to wipe local library"
        );
        return Ok(PullSyncResult::default());
    }

    let output_dir = PathBuf::from(settings.read().await.downloads.output_path.clone());
    if let Err(e) = FileService::ensure_dir(&output_dir).await {
        error!(
            "Failed to ensure output directory {}: {e}",
            output_dir.display()
        );
        return Err(DeviceError::AdbIo {
            operation: "mkdir output_dir",
            source: e,
        });
    }

    if mirror {
        library.reindex().await;
    }

    let local_tracks = library.active_tracks().await;
    let local_rel_lower: HashSet<String> = local_tracks
        .iter()
        .filter_map(|t| {
            let name = t.path.file_name().and_then(|f| f.to_str())?;
            let artist_dir = domain::clean_filename(&t.metadata.artist);
            Some(format!("{artist_dir}/{name}").to_lowercase())
        })
        .collect();

    let mut result = PullSyncResult::default();
    let remote_root = remote_dir.trim_end_matches('/');

    for (rel, target_rel) in &remote_entries {
        if local_rel_lower.contains(&rel.to_lowercase()) {
            continue;
        }
        let remote_full = format!("{remote_root}/{rel}");
        let mut actual_rel = target_rel.clone();
        let mut local_full = output_dir.join(&actual_rel);
        // Never overwrite an existing local file that belongs to a different artist
        // (checked via `local_rel_lower` above).
        if local_full.exists() && actual_rel.components().count() == 1 {
            let parent = Path::new(rel)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            if let Some(filename) = Path::new(rel).file_name().and_then(|f| f.to_str()) {
                actual_rel = PathBuf::from(domain::clean_filename(parent)).join(filename);
                local_full = output_dir.join(&actual_rel);
            }
        }
        if let Err(e) = FileService::ensure_parent_dir(&local_full).await {
            result.failed += 1;
            error!(
                "[{device}] Failed to create parent dir for {}: {e}",
                local_full.display()
            );
            continue;
        }
        let Some(local_str) = local_full.to_str() else {
            result.failed += 1;
            continue;
        };

        match files::pull_atomic(device, &remote_full, local_str).await {
            Ok(()) => {
                result.pulled += 1;
                info!("[{device}] Pulled {rel} -> {}", actual_rel.display());
            }
            Err(e) => {
                result.failed += 1;
                error!("[{device}] Failed to pull {rel}: {e}");
            }
        }
    }

    if mirror {
        for track in &local_tracks {
            let Some(name) = track.path.file_name().and_then(|f| f.to_str()) else {
                continue;
            };
            let artist_dir = domain::clean_filename(&track.metadata.artist);
            let rel_lower = format!("{artist_dir}/{name}").to_lowercase();
            if remote_rel_lower.contains(&rel_lower) {
                continue;
            }
            match FileService::remove_file_if_exists(&track.path).await {
                Ok(()) => {
                    result.deleted += 1;
                    info!("[{device}] Removed local track not on player: {name}");
                    if let Some(parent) = track.path.parent()
                        && parent != output_dir
                    {
                        let _ = tokio::fs::remove_dir(parent).await;
                    }
                }
                Err(e) => {
                    result.failed += 1;
                    error!("[{device}] Failed to remove local track {name}: {e}");
                }
            }
        }
    }

    library.reindex().await;
    registry::update_last_sync_time(device);
    info!(
        "[{device}] Pull sync complete (mirror={mirror}, pulled={}, deleted={}, failed={})",
        result.pulled, result.deleted, result.failed
    );

    Ok(result)
}
