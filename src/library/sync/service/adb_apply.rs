use std::{collections::HashSet, path::PathBuf};

use super::{
    LibrarySyncService, PreparedSync,
    adb::write_device_manifest,
    helpers::{
        PendingStateChanges, fs_stats, old_remote_rel_path, save_peer_base, update_sync_meta,
    },
    now_ms,
};
use crate::{
    devices::files,
    infra::FileService,
    library::sync::{
        error::LibrarySyncError, model::is_safe_rel_path, plan::build_peer_manifest_after_actions,
    },
};

impl LibrarySyncService {
    pub(super) async fn apply_adb_inner(
        &self,
        device: &str,
        remote_dir: &str,
        prepared: &PreparedSync,
    ) -> Result<(), LibrarySyncError> {
        let now = now_ms();
        let root = remote_dir.trim_end_matches('/').to_string();
        let local_tracks = self.local_track_map().await;
        files::ensure_dir(device, &root).await?;
        let output_dir = PathBuf::from(self.settings.read().await.downloads.output_path.clone());
        FileService::ensure_dir(&output_dir).await?;

        let mut changes = PendingStateChanges::default();

        for entry in &prepared.plan.to_local_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            let remote = format!("{root}/{}", entry.rel_path);
            let target = output_dir.join(&entry.rel_path);
            if let Some(existing) = local_tracks.get(&entry.key)
                && existing.path != target
            {
                let _ = FileService::remove_file_if_exists(&existing.path).await;
            }
            FileService::ensure_parent_dir(&target).await?;
            let Some(target_str) = target.to_str() else {
                continue;
            };
            files::pull_atomic(device, &remote, target_str).await?;
            let (size, mtime) = fs_stats(&target).await?;
            changes.record_local_write(entry, target.to_string_lossy().into_owned(), size, mtime);
        }
        self.record_local_deletes(&mut changes, &prepared.plan.to_local_delete, &local_tracks)
            .await;
        self.flush_state_changes(&changes).await?;

        // Apply local -> device changes.
        let mut dirs: Vec<String> = Vec::new();
        let mut seen_dirs: HashSet<String> = HashSet::new();
        for entry in &prepared.plan.to_remote_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            if let Some((parent, _)) = entry.rel_path.split_once('/') {
                let dir = format!("{root}/{parent}");
                if seen_dirs.insert(dir.clone()) {
                    dirs.push(dir);
                }
            }
        }
        if !dirs.is_empty() {
            files::ensure_dirs(device, &dirs).await?;
        }
        for entry in &prepared.plan.to_remote_write {
            let Some(track) = local_tracks.get(&entry.key) else {
                return Err(LibrarySyncError::MissingLocalFile(entry.rel_path.clone()));
            };
            let Some(local) = track.path.to_str() else {
                return Err(LibrarySyncError::MissingLocalFile(
                    track.path.to_string_lossy().into_owned(),
                ));
            };
            let remote = format!("{root}/{}", entry.rel_path);
            files::push_atomic(device, local, &remote).await?;
        }
        for action in &prepared.plan.to_remote_delete {
            if let Some(rel) = old_remote_rel_path(prepared, &action.key)
                && is_safe_rel_path(&rel)
            {
                let remote = format!("{root}/{rel}");
                let _ = files::delete_file(device, &remote).await;
                if let Some((parent, _)) = rel.split_once('/') {
                    let _ = files::delete_dir(device, &format!("{root}/{parent}")).await;
                }
            }
        }

        update_sync_meta(prepared, now)?;

        let new_peer_manifest = build_peer_manifest_after_actions(
            &prepared.remote_manifest,
            &prepared.plan.to_remote_write,
            &prepared.plan.to_remote_delete,
            prepared.merged_clock.clone(),
            now,
        );
        write_device_manifest(device, &root, &new_peer_manifest).await?;
        files::sync_device_fs(device).await?;

        // The manifest read from the device was the player's old state; the new manifest
        // is the common state after this sync. Store it as the base for future merges.
        save_peer_base(prepared, new_peer_manifest, now)?;

        Ok(())
    }
}
