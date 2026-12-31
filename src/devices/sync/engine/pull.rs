use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use tracing::{error, info, warn};

use super::{ProgressEmitter, PullSyncResult};
use crate::{
    devices::{
        DeviceError, files,
        registry::{self, SyncGuard},
    },
    domain::{self, AudioFormat},
    infra::{EventBus, FileService},
    library::LibraryService,
    settings::SettingsManager,
};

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
