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
    downloader::{OperationProgress, ServerEvent},
    infra::{EventBus, FileService},
    library::{LibraryService, LibraryTrack},
    settings::SettingsManager,
};

struct ProgressEmitter<'a> {
    events: &'a EventBus,
    id: String,
    label: String,
}

impl<'a> ProgressEmitter<'a> {
    fn new(events: &'a EventBus, id: String, label: String) -> Self {
        Self { events, id, label }
    }

    fn update(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::OperationProgress {
            operation: OperationProgress {
                id: self.id.clone(),
                label: self.label.clone(),
                phase: phase.into(),
                current,
                total,
                done: false,
                error: None,
            },
        });
    }

    fn finish(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::OperationProgress {
            operation: OperationProgress {
                id: self.id.clone(),
                label: self.label.clone(),
                phase: phase.into(),
                current,
                total,
                done: true,
                error: None,
            },
        });
    }

    fn fail(&self, error: impl Into<String>) {
        let error = error.into();
        self.events.publish(ServerEvent::OperationProgress {
            operation: OperationProgress {
                id: self.id.clone(),
                label: self.label.clone(),
                phase: error.clone(),
                current: 0,
                total: None,
                done: true,
                error: Some(error),
            },
        });
    }
}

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
        .filter(|f| !f.starts_with(".vortex/"))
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
    events: &EventBus,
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

    let progress = ProgressEmitter::new(
        events,
        format!("adb-sync:{device}"),
        format!("Syncing to {device}"),
    );
    progress.update("Scanning device files...", 0, None);

    if let Err(e) = files::ensure_dir(device, remote_dir).await {
        progress.fail(e.to_string());
        return Err(e);
    }

    let remote_files = match files::list_files(device, remote_dir).await {
        Ok(f) => f,
        Err(e) => {
            progress.fail(e.to_string());
            return Err(e);
        }
    };

    let diff = {
        let tracks = library.active_tracks().await;
        if tracks.is_empty() {
            progress.finish("No local tracks to sync", 0, None);
            return Ok(());
        }
        diff_local_and_remote(&tracks, &remote_files)
    };

    if diff.to_push.is_empty() && diff.to_delete.is_empty() {
        info!("[{device}] Sync not needed, no changes");
        registry::update_last_sync_time(device);
        progress.finish("Already up to date", 0, None);
        return Ok(());
    }

    info!("[{device}] Syncing ADB device -> {remote_dir}");
    let total_ops = (diff.to_push.len() + diff.to_delete.len()) as u64;
    let mut completed_ops = 0u64;

    if !diff.to_push.is_empty() {
        info!("[{device}] Pushing {} tracks", diff.to_push.len());
        let push_len = diff.to_push.len() as u64;
        if let Err(e) = push_tracks(
            device,
            remote_dir,
            diff.to_push,
            &progress,
            &mut completed_ops,
            total_ops,
        )
        .await
        {
            progress.fail(e.to_string());
            return Err(e);
        }
        if completed_ops < push_len {
            completed_ops = push_len;
        }
    }

    if !diff.to_delete.is_empty() {
        info!(
            "[{device}] Removing {} orphaned tracks",
            diff.to_delete.len()
        );
        delete_tracks(
            device,
            remote_dir,
            &diff.to_delete,
            &progress,
            &mut completed_ops,
            total_ops,
        )
        .await;
    }

    progress.update("Flushing device storage...", completed_ops, Some(total_ops));
    if let Err(e) = files::sync_device_fs(device).await {
        progress.fail(e.to_string());
        return Err(e);
    }
    registry::update_last_sync_time(device);
    progress.finish("Sync complete", total_ops, Some(total_ops));
    info!("[{device}] Sync complete");

    Ok(())
}

fn is_valid_artist_dir(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\'])
}

async fn push_tracks(
    device: &str,
    remote_dir: &str,
    tracks: Vec<PushTask>,
    progress: &ProgressEmitter<'_>,
    completed_ops: &mut u64,
    total_ops: u64,
) -> Result<(), DeviceError> {
    let (mut pushed, mut failed) = (0u64, 0u64);

    let mut unique_dirs = Vec::new();
    let mut seen_dirs = HashSet::new();
    let mut failed_dirs = HashSet::new();
    for task in &tracks {
        if task.local_path.to_str().is_none() {
            continue;
        }
        let parent = format!("{remote_dir}/{}", task.artist_dir);
        if !is_valid_artist_dir(&task.artist_dir) {
            failed_dirs.insert(parent);
            continue;
        }
        if seen_dirs.insert(parent.clone()) {
            unique_dirs.push(parent);
        }
    }

    for chunk in unique_dirs.chunks(50) {
        if let Err(e) = files::ensure_dirs(device, chunk).await {
            for dir in chunk {
                error!("mkdir {dir}: {e}");
                failed_dirs.insert(dir.clone());
            }
        }
    }

    for task in &tracks {
        progress.update(
            format!("Pushing {}", task.rel_path),
            *completed_ops,
            Some(total_ops),
        );
        let Some(local) = task.local_path.to_str() else {
            warn!("Invalid path: {}", task.local_path.display());
            failed += 1;
            *completed_ops += 1;
            continue;
        };

        let parent = format!("{remote_dir}/{}", task.artist_dir);
        if failed_dirs.contains(&parent) {
            error!("mkdir {parent}: directory could not be created");
            failed += 1;
            *completed_ops += 1;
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
        *completed_ops += 1;
    }

    if failed > 0 {
        warn!("Track push completed with failures (pushed: {pushed}, failed: {failed})");
        return Err(DeviceError::PushFailed { failed });
    } else {
        info!("Track push completed successfully ({pushed} tracks)");
    }
    Ok(())
}

async fn delete_tracks(
    device: &str,
    remote_dir: &str,
    paths: &[String],
    progress: &ProgressEmitter<'_>,
    completed_ops: &mut u64,
    total_ops: u64,
) {
    let mut parents_to_clean = HashSet::new();

    for rel in paths {
        progress.update(format!("Removing {rel}"), *completed_ops, Some(total_ops));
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
        *completed_ops += 1;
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
    events: &EventBus,
) -> Result<PullSyncResult, DeviceError> {
    let _guard = SyncGuard::acquire(device).await;
    let _pull_guard = registry::PullGuard::acquire();

    let label = if mirror {
        format!("Mirroring from {device}")
    } else {
        format!("Importing from {device}")
    };
    let progress = ProgressEmitter::new(events, format!("adb-pull:{device}"), label);
    progress.update("Listing device files...", 0, None);

    let remote_files = match files::list_files(device, remote_dir).await {
        Ok(f) => f,
        Err(e) => {
            progress.fail(e.to_string());
            return Err(e);
        }
    };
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
        progress.finish("No audio files on device (skipped mirror)", 0, None);
        return Ok(PullSyncResult::default());
    }

    let output_dir = PathBuf::from(settings.read().await.downloads.output_path.clone());
    if let Err(e) = FileService::ensure_dir(&output_dir).await {
        error!(
            "Failed to ensure output directory {}: {e}",
            output_dir.display()
        );
        progress.fail(e.to_string());
        return Err(DeviceError::AdbIo {
            operation: "mkdir output_dir",
            source: e,
        });
    }

    if mirror {
        progress.update("Reindexing local library...", 0, None);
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

    let to_pull: Vec<_> = remote_entries
        .iter()
        .filter(|(rel, _)| !local_rel_lower.contains(&rel.to_lowercase()))
        .collect();

    let to_delete: Vec<_> = if mirror {
        local_tracks
            .iter()
            .filter_map(|track| {
                let name = track.path.file_name().and_then(|f| f.to_str())?;
                let artist_dir = domain::clean_filename(&track.metadata.artist);
                let rel_lower = format!("{artist_dir}/{name}").to_lowercase();
                if remote_rel_lower.contains(&rel_lower) {
                    None
                } else {
                    Some((track, name))
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    let total_ops = (to_pull.len() + to_delete.len()) as u64;
    let mut completed_ops = 0u64;
    let mut result = PullSyncResult::default();
    let remote_root = remote_dir.trim_end_matches('/');

    for (rel, target_rel) in to_pull {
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
        progress.update(
            format!("Importing {}", actual_rel.display()),
            completed_ops,
            Some(total_ops),
        );
        if let Err(e) = FileService::ensure_parent_dir(&local_full).await {
            result.failed += 1;
            completed_ops += 1;
            error!(
                "[{device}] Failed to create parent dir for {}: {e}",
                local_full.display()
            );
            continue;
        }
        let Some(local_str) = local_full.to_str() else {
            result.failed += 1;
            completed_ops += 1;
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
        completed_ops += 1;
    }

    for (track, name) in to_delete {
        progress.update(format!("Removing {name}"), completed_ops, Some(total_ops));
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
        completed_ops += 1;
    }

    progress.update(
        "Reindexing local library...",
        completed_ops,
        Some(total_ops),
    );
    library.reindex().await;
    registry::update_last_sync_time(device);
    let summary = if result.failed > 0 {
        format!(
            "{} imported, {} deleted, {} failed",
            result.pulled, result.deleted, result.failed
        )
    } else if mirror {
        format!("{} imported, {} deleted", result.pulled, result.deleted)
    } else {
        format!("{} imported", result.pulled)
    };
    progress.finish(summary, total_ops, Some(total_ops));
    info!(
        "[{device}] Pull sync complete (mirror={mirror}, pulled={}, deleted={}, failed={})",
        result.pulled, result.deleted, result.failed
    );

    Ok(result)
}
