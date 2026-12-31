use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use tracing::{error, info, warn};

use super::{
    PullSyncResult,
    local_rel_key::{local_rel_keys, plan_remote_entries},
};
use crate::{
    devices::{
        DeviceError, files,
        registry::{self, SyncGuard},
    },
    domain::AudioFormat,
    events::{OperationEmitter, OperationKind},
    infra::{EventBus, FileService},
    library::{LibraryService, sync::lock_device},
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
    let _device_lock = lock_device(device).await;
    let _pull_guard = registry::PullGuard::acquire();

    let label = if mirror {
        format!("Mirroring from {device}")
    } else {
        format!("Importing from {device}")
    };
    let progress = OperationEmitter::for_scope(events, OperationKind::AdbPull, device, label);
    progress.update("Listing device files...", 0, None);

    let remote_files = match files::list_files(device, remote_dir).await {
        Ok(f) => f,
        Err(e) => {
            progress.fail(e.to_string());
            return Err(e);
        }
    };
    let mut sorted_remote: Vec<String> = remote_files.into_iter().collect();
    sorted_remote.sort();

    let mut audio_remote: Vec<(String, String)> = Vec::new();
    for rel in sorted_remote {
        let path = Path::new(&rel);
        if AudioFormat::from_path(path) == AudioFormat::Unknown {
            continue;
        }
        let Some(filename) = path
            .file_name()
            .and_then(|f| f.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        audio_remote.push((rel, filename));
    }

    if audio_remote.is_empty() && mirror {
        warn!(
            "[{device}] Remote directory {remote_dir} has no audio files; refusing to wipe local library"
        );
        progress.finish("No audio files on device (skipped mirror)", 0, None);
        return Ok(PullSyncResult::default());
    }

    let output_dir = PathBuf::from(settings.read().await.downloads.output_path.clone());
    if let Err(e) = tokio::fs::create_dir_all(&output_dir).await {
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
        if let Err(e) = library.reindex().await {
            error!("[{device}] Failed to reindex local library: {e}");
            progress.fail(e.to_string());
            return Err(DeviceError::AdbIo {
                operation: "reindex library",
                source: std::io::Error::other(e),
            });
        }
    }

    let local_tracks = library.active_tracks().await;
    let local_key_sets: Vec<HashSet<String>> = local_tracks
        .iter()
        .map(|track| local_rel_keys(track, &output_dir))
        .collect();
    let remote_entries =
        plan_remote_entries(audio_remote, &local_tracks, &local_key_sets, &output_dir);
    let remote_keys: HashSet<String> = remote_entries
        .iter()
        .flat_map(|(_, _, keys)| keys.iter().cloned())
        .collect();

    let to_pull: Vec<_> = remote_entries
        .iter()
        .filter(|(_, _, keys)| !local_key_sets.iter().any(|local| !local.is_disjoint(keys)))
        .collect();

    let to_delete = if mirror {
        local_tracks
            .iter()
            .zip(local_key_sets.iter())
            .filter_map(|(track, keys)| {
                if keys.iter().any(|key| remote_keys.contains(key)) {
                    return None;
                }
                let name = track.path.file_name().and_then(|f| f.to_str())?;
                Some((track, name))
            })
            .collect()
    } else {
        Vec::new()
    };

    let total_ops = (to_pull.len() + to_delete.len()) as u64;
    let mut completed_ops = 0u64;
    let mut result = PullSyncResult::default();
    let remote_root = remote_dir.trim_end_matches('/');

    for (rel, target_rel, _) in to_pull {
        let remote_full = format!("{remote_root}/{rel}");
        let local_full = output_dir.join(target_rel);
        progress.update(
            format!("Importing {}", target_rel.display()),
            completed_ops,
            Some(total_ops),
        );
        let ensure_parent = match local_full.parent() {
            Some(parent) => tokio::fs::create_dir_all(parent).await,
            None => Ok(()),
        };
        if let Err(e) = ensure_parent {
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
                info!("[{device}] Pulled {rel} -> {}", target_rel.display());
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
    if let Err(e) = library.reindex().await {
        error!("[{device}] Failed to reindex local library: {e}");
        progress.fail(e.to_string());
        return Err(DeviceError::AdbIo {
            operation: "reindex library",
            source: std::io::Error::other(e),
        });
    }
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
    if result.failed > 0 {
        progress.fail(summary);
    } else {
        progress.finish(summary, total_ops, Some(total_ops));
    }
    info!(
        "[{device}] Pull sync complete (mirror={mirror}, pulled={}, deleted={}, failed={})",
        result.pulled, result.deleted, result.failed
    );

    Ok(result)
}
