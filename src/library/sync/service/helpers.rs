use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::{Path, PathBuf},
};

use super::{LibrarySyncService, PreparedSync, now_ms};
use crate::{
    infra::system_time_to_secs,
    library::{
        LibraryTrack,
        sync::{
            error::LibrarySyncError,
            model::{LibraryManifest, ManifestEntry, SyncOutcomeDto, Tombstone},
            plan::{DeleteAction, restore_base_for_skipped},
            state::{self, LocalTrackState, PeerState, SyncMeta},
        },
    },
};

#[derive(Default)]
pub(super) struct PendingStateChanges {
    state_upserts: HashMap<String, LocalTrackState>,
    state_removes: HashSet<String>,
    tomb_upserts: HashMap<String, Tombstone>,
    tomb_removes: HashSet<String>,
}

impl PendingStateChanges {
    pub(super) fn record_local_write(
        &mut self,
        entry: &ManifestEntry,
        local_path: String,
        size: u64,
        mtime: u64,
    ) {
        self.state_removes.remove(&entry.key);
        self.tomb_removes.insert(entry.key.clone());
        self.state_upserts.insert(
            entry.key.clone(),
            LocalTrackState {
                key: entry.key.clone(),
                artist: entry.artist.clone(),
                title: entry.title.clone(),
                rel_path: entry.rel_path.clone(),
                local_path,
                size,
                mtime,
                updated_at: entry.updated_at,
            },
        );
    }

    fn record_local_delete(&mut self, action: &DeleteAction) {
        self.state_removes.insert(action.key.clone());
        self.tomb_upserts.insert(
            action.key.clone(),
            Tombstone {
                key: action.key.clone(),
                deleted_at: action.deleted_at,
            },
        );
        self.tomb_removes.remove(&action.key);
    }
}

impl LibrarySyncService {
    pub(super) async fn finish_apply<Fut>(
        &self,
        prepared: &PreparedSync,
        op_id: &str,
        label: &str,
        apply: Fut,
    ) -> Result<SyncOutcomeDto, LibrarySyncError>
    where
        Fut: Future<Output = Result<(), LibrarySyncError>>,
    {
        if !prepared.plan.conflicts.is_empty() {
            return Ok(SyncOutcomeDto {
                status: "conflicts".to_string(),
                pulled: 0,
                deleted_local: 0,
                pushed: 0,
                deleted_remote: 0,
                conflicts: prepared.plan.conflicts.clone(),
                message: "Resolve conflicts before syncing".to_string(),
            });
        }
        self.progress(op_id, label, "Applying library changes...", false, None)
            .await;
        if let Err(e) = apply.await {
            self.progress(op_id, label, &e.to_string(), true, Some(e.to_string()))
                .await;
            return Err(e);
        }
        let pulled = prepared.plan.to_local_write.len() as u64;
        let deleted_local = prepared.plan.to_local_delete.len() as u64;
        let pushed = prepared.plan.to_remote_write.len() as u64;
        let deleted_remote = prepared.plan.to_remote_delete.len() as u64;
        let message = format!(
            "Synced: pulled {pulled}, deleted {deleted_local}, pushed {pushed}, removed {deleted_remote}"
        );
        self.progress(op_id, label, &message, true, None).await;
        Ok(SyncOutcomeDto {
            status: "applied".to_string(),
            pulled,
            deleted_local,
            pushed,
            deleted_remote,
            conflicts: Vec::new(),
            message,
        })
    }

    pub(super) async fn record_local_deletes(
        &self,
        changes: &mut PendingStateChanges,
        actions: &[DeleteAction],
        local_tracks: &HashMap<String, LibraryTrack>,
    ) {
        for action in actions {
            if let Some(track) = local_tracks.get(&action.key) {
                let _ = self.library.remove_tracks(vec![track.metadata.id]).await;
            }
            changes.record_local_delete(action);
        }
    }

    pub(super) async fn flush_state_changes(
        &self,
        changes: &PendingStateChanges,
    ) -> Result<(), LibrarySyncError> {
        if !changes.state_upserts.is_empty() || !changes.state_removes.is_empty() {
            state::apply_track_state_changes(&changes.state_upserts, &changes.state_removes)?;
        }
        if !changes.tomb_upserts.is_empty() || !changes.tomb_removes.is_empty() {
            state::apply_tombstone_changes(&changes.tomb_upserts, &changes.tomb_removes)?;
        }
        if !changes.state_upserts.is_empty()
            || !changes.state_removes.is_empty()
            || !changes.tomb_upserts.is_empty()
        {
            self.library.reindex().await;
        }
        Ok(())
    }
}

pub(super) fn update_sync_meta(
    prepared: &PreparedSync,
    now: u64,
) -> Result<SyncMeta, LibrarySyncError> {
    let mut meta = state::get_or_init_meta()?;
    let clock_changed = meta.clock != prepared.merged_clock;
    meta.clock = prepared.merged_clock.clone();
    if clock_changed
        || !prepared.plan.to_local_write.is_empty()
        || !prepared.plan.to_local_delete.is_empty()
    {
        meta.updated_at = now;
    }
    state::save_meta(&meta)?;
    Ok(meta)
}

pub(super) fn save_peer_base(
    prepared: &PreparedSync,
    mut base: LibraryManifest,
    now: u64,
) -> Result<(), LibrarySyncError> {
    restore_base_for_skipped(
        &mut base,
        prepared.base_manifest.as_ref(),
        &prepared.plan.skipped_keys,
    );
    state::save_peer(&PeerState {
        peer_id: prepared.peer_key.clone(),
        name: prepared.peer_name.clone(),
        kind: prepared.peer_kind.clone(),
        last_manifest: Some(base),
        last_synced_at: now,
    })?;
    Ok(())
}

pub(super) fn old_remote_rel_path(prepared: &PreparedSync, key: &str) -> Option<String> {
    prepared
        .remote_manifest
        .entries
        .get(key)
        .or_else(|| {
            prepared
                .base_manifest
                .as_ref()
                .and_then(|b| b.entries.get(key))
        })
        .map(|e| e.rel_path.clone())
}

pub(super) async fn copy_file_atomic(
    source: &Path,
    target: &Path,
) -> Result<(u64, u64), LibrarySyncError> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = PathBuf::from(format!("{}.part", target.display()));
    if let Err(e) = tokio::fs::copy(source, &tmp).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(LibrarySyncError::Io(e));
    }
    if let Err(e) = tokio::fs::rename(&tmp, target).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(LibrarySyncError::Io(e));
    }
    fs_stats(target).await
}

pub(super) async fn fs_stats(path: &Path) -> Result<(u64, u64), LibrarySyncError> {
    let meta = tokio::fs::metadata(path).await?;
    let size = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .map(system_time_to_secs)
        .unwrap_or_else(|| now_ms() / 1000);
    Ok((size, mtime))
}
