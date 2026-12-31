use std::{
    collections::HashMap,
    future::Future,
    path::{Path, PathBuf},
};

use super::{
    LibrarySyncService, PreparedSync,
    helpers::{PendingStateChanges, old_remote_rel_path},
};
use crate::{
    infra::FileService,
    library::{
        LibraryTrack,
        sync::{
            error::LibrarySyncError,
            model::{ManifestEntry, is_safe_rel_path},
        },
    },
};

pub(super) fn validate_rel_path(rel_path: &str) -> Result<(), LibrarySyncError> {
    if is_safe_rel_path(rel_path) {
        return Ok(());
    }
    Err(LibrarySyncError::UnsafePath(rel_path.to_string()))
}

pub(super) async fn apply_local_writes<S, ResolveSource, Transfer, Fut>(
    service: &LibrarySyncService,
    prepared: &PreparedSync,
    local_tracks: &HashMap<String, LibraryTrack>,
    output_dir: &Path,
    mut resolve_source: ResolveSource,
    mut transfer: Transfer,
) -> Result<(), LibrarySyncError>
where
    ResolveSource: FnMut(&ManifestEntry) -> Result<S, LibrarySyncError>,
    Transfer: FnMut(S, PathBuf) -> Fut,
    Fut: Future<Output = Result<Option<(u64, u64)>, LibrarySyncError>>,
{
    let mut changes = PendingStateChanges::default();
    for entry in &prepared.plan.to_local_write {
        validate_rel_path(&entry.rel_path)?;
        let source = resolve_source(entry)?;
        let target = output_dir.join(&entry.rel_path);
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let Some((size, mtime)) = transfer(source, target.clone()).await? else {
            continue;
        };
        if let Some(existing) = local_tracks.get(&entry.key)
            && existing.path != target
        {
            FileService::remove_file_if_exists(&existing.path).await?;
        }
        changes.record_local_write(entry, target.to_string_lossy().into_owned(), size, mtime);
    }
    service
        .record_local_deletes(&mut changes, &prepared.plan.to_local_delete, local_tracks)
        .await?;
    service.flush_state_changes(&changes).await?;
    Ok(())
}

pub(super) async fn apply_remote_writes<Transfer, Fut>(
    prepared: &PreparedSync,
    local_tracks: &HashMap<String, LibraryTrack>,
    mut transfer: Transfer,
) -> Result<(), LibrarySyncError>
where
    Transfer: FnMut(ManifestEntry, LibraryTrack) -> Fut,
    Fut: Future<Output = Result<(), LibrarySyncError>>,
{
    for entry in &prepared.plan.to_remote_write {
        validate_rel_path(&entry.rel_path)?;
        let Some(track) = local_tracks.get(&entry.key) else {
            return Err(LibrarySyncError::MissingLocalFile(entry.rel_path.clone()));
        };
        transfer(entry.clone(), track.clone()).await?;
    }
    Ok(())
}

pub(super) async fn apply_remote_deletes<Delete, Fut>(
    prepared: &PreparedSync,
    mut delete: Delete,
) -> Result<(), LibrarySyncError>
where
    Delete: FnMut(String) -> Fut,
    Fut: Future<Output = Result<(), LibrarySyncError>>,
{
    for action in &prepared.plan.to_remote_delete {
        let Some(rel) = old_remote_rel_path(prepared, &action.key) else {
            continue;
        };
        if !is_safe_rel_path(&rel) {
            continue;
        }
        delete(rel).await?;
    }
    Ok(())
}
