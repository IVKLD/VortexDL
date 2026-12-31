use std::{
    collections::{HashMap, HashSet},
    future::Future,
};

use super::{LibrarySyncService, PreparedSync};
use crate::{
    downloader::OperationKind,
    infra::db::apply_json_changes,
    library::{
        LibraryTrack,
        sync::{
            error::LibrarySyncError,
            model::{LibraryManifest, ManifestEntry, SyncOutcomeDto, Tombstone},
            plan::{DeleteAction, restore_base_for_skipped},
            state::{self, LocalTrackState, PeerState, SyncMeta, TOMBS_TABLE, TRACKS_TABLE},
        },
    },
};

#[derive(Default)]
pub(super) struct PendingStateChanges {
    pub(super) state_upserts: HashMap<String, LocalTrackState>,
    pub(super) state_removes: HashSet<String>,
    pub(super) tomb_upserts: HashMap<String, Tombstone>,
    pub(super) tomb_removes: HashSet<String>,
}

impl PendingStateChanges {
    fn needs_reindex(&self) -> bool {
        !self.state_upserts.is_empty()
            || !self.state_removes.is_empty()
            || !self.tomb_upserts.is_empty()
    }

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
        kind: OperationKind,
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
                status: SyncOutcomeDto::STATUS_CONFLICTS.to_string(),
                pulled: 0,
                deleted_local: 0,
                pushed: 0,
                deleted_remote: 0,
                conflicts: prepared.plan.conflicts.clone(),
                message: "Resolve conflicts before syncing".to_string(),
            });
        }
        self.progress(
            kind,
            op_id,
            label,
            "Applying library changes...",
            false,
            None,
        );
        if let Err(e) = apply.await {
            self.progress(kind, op_id, label, &e.to_string(), true, Some(e.to_string()));
            return Err(e);
        }
        let pulled = prepared.plan.to_local_write.len() as u64;
        let deleted_local = prepared.plan.to_local_delete.len() as u64;
        let pushed = prepared.plan.to_remote_write.len() as u64;
        let deleted_remote = prepared.plan.to_remote_delete.len() as u64;
        let message = format!(
            "Synced: pulled {pulled}, deleted {deleted_local}, pushed {pushed}, removed {deleted_remote}"
        );
        self.progress(kind, op_id, label, &message, true, None);
        Ok(SyncOutcomeDto {
            status: SyncOutcomeDto::STATUS_APPLIED.to_string(),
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

    pub(super) async fn apply_pending_state_changes(
        &self,
        changes: &PendingStateChanges,
    ) -> Result<(), LibrarySyncError> {
        apply_json_changes(TRACKS_TABLE, &changes.state_upserts, &changes.state_removes)?;
        apply_json_changes(TOMBS_TABLE, &changes.tomb_upserts, &changes.tomb_removes)?;
        Ok(())
    }

    pub(super) async fn flush_state_changes(
        &self,
        changes: &PendingStateChanges,
    ) -> Result<(), LibrarySyncError> {
        self.apply_pending_state_changes(changes).await?;
        if changes.needs_reindex() {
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
