use std::path::PathBuf;

use super::{
    LibrarySyncService, PreparedSync,
    helpers::{
        PendingStateChanges, copy_file_atomic, old_remote_rel_path, save_peer_base,
        update_sync_meta,
    },
    now_ms,
};
use crate::{
    infra::FileService,
    library::sync::{error::LibrarySyncError, git, model::is_safe_rel_path, state},
};

impl LibrarySyncService {
    pub(super) async fn apply_git_inner(
        &self,
        prepared: &PreparedSync,
    ) -> Result<(), LibrarySyncError> {
        let now = now_ms();
        let local_tracks = self.local_track_map().await;

        git::checkout_remote(&prepared.branch, prepared.has_remote).await?;
        git::ensure_lfs_setup().await?;

        let (output_path, sync_settings) = {
            let settings = self.settings.read().await;
            (
                settings.downloads.output_path.clone(),
                settings.library_sync.clone(),
            )
        };
        let output_dir = PathBuf::from(output_path);
        FileService::ensure_dir(&output_dir).await?;

        let mut changes = PendingStateChanges::default();

        // Apply remote -> local changes.
        for entry in &prepared.plan.to_local_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            let source = git::repo_dir().join("music").join(&entry.rel_path);
            if !source.exists() {
                return Err(LibrarySyncError::MissingRemoteFile(entry.rel_path.clone()));
            }
            let target = output_dir.join(&entry.rel_path);
            if let Some(existing) = local_tracks.get(&entry.key)
                && existing.path != target
            {
                let _ = FileService::remove_file_if_exists(&existing.path).await;
            }
            let (size, mtime) = copy_file_atomic(&source, &target).await?;
            changes.record_local_write(entry, target.to_string_lossy().into_owned(), size, mtime);
        }
        self.record_local_deletes(&mut changes, &prepared.plan.to_local_delete, &local_tracks)
            .await;
        self.flush_state_changes(&changes).await?;

        let meta = update_sync_meta(prepared, now)?;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let new_local_manifest =
            self.build_manifest(&meta, &states, &tombstones, &prepared.device_name);

        // Apply local -> remote (git working tree + manifest) changes.
        let repo_music = git::repo_dir().join("music");
        for entry in &prepared.plan.to_remote_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            let Some(track) = local_tracks.get(&entry.key) else {
                return Err(LibrarySyncError::MissingLocalFile(entry.rel_path.clone()));
            };
            if let Some(old) = prepared.remote_manifest.entries.get(&entry.key)
                && old.rel_path != entry.rel_path
            {
                let old_path = repo_music.join(&old.rel_path);
                let _ = FileService::remove_file_if_exists(&old_path).await;
            }
            if let Some(old) = prepared
                .base_manifest
                .as_ref()
                .and_then(|b| b.entries.get(&entry.key))
                && old.rel_path != entry.rel_path
            {
                let old_path = repo_music.join(&old.rel_path);
                let _ = FileService::remove_file_if_exists(&old_path).await;
            }
            let target = repo_music.join(&entry.rel_path);
            copy_file_atomic(&track.path, &target).await?;
        }
        for action in &prepared.plan.to_remote_delete {
            if let Some(rel) = old_remote_rel_path(prepared, &action.key)
                && is_safe_rel_path(&rel)
            {
                let path = repo_music.join(&rel);
                let _ = FileService::remove_file_if_exists(&path).await;
            }
        }

        let devices_dir = git::repo_dir().join(".vortex").join("devices");
        std::fs::create_dir_all(&devices_dir)?;
        let manifest_path = devices_dir.join(format!("{}.json", prepared.device_id));
        std::fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&new_local_manifest)?,
        )?;

        git::commit_and_push(
            &prepared.branch,
            &format!(
                "library sync ({})",
                if prepared.device_name.is_empty() {
                    &prepared.device_id
                } else {
                    &prepared.device_name
                }
            ),
            &sync_settings,
        )
        .await?;

        // Base for the next git three-way merge is the set of peer manifests we just read.
        save_peer_base(prepared, prepared.remote_manifest.clone(), now)?;

        Ok(())
    }
}
