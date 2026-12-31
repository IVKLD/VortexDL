use std::path::PathBuf;

use super::{
    LibrarySyncService, PreparedSync,
    apply_plan::{apply_local_writes, apply_remote_deletes, apply_remote_writes},
    helpers::{save_peer_base, update_sync_meta},
};
use crate::{
    infra::{FileService, now_ms},
    library::sync::{error::LibrarySyncError, git, plan::build_peer_manifest_after_actions, state},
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
        tokio::fs::create_dir_all(&output_dir).await?;

        // Apply remote -> local changes.
        apply_local_writes(
            self,
            prepared,
            &local_tracks,
            &output_dir,
            |entry| {
                let source = git::repo_dir().join("music").join(&entry.rel_path);
                if !source.exists() {
                    return Err(LibrarySyncError::MissingRemoteFile(entry.rel_path.clone()));
                }
                Ok(source)
            },
            |source, target| async move {
                Ok(Some(FileService::copy_atomic(&source, &target).await?))
            },
        )
        .await?;

        let meta = update_sync_meta(prepared, now)?;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let new_local_manifest =
            self.build_manifest(&meta, &states, &tombstones, &prepared.device_name);

        // Apply local -> remote (git working tree + manifest) changes.
        let repo_music = git::repo_dir().join("music");
        apply_remote_writes(prepared, &local_tracks, |entry, track| {
            let repo_music = repo_music.clone();
            let old_paths: Vec<PathBuf> = [
                Some(&prepared.remote_manifest),
                prepared.base_manifest.as_ref(),
            ]
            .into_iter()
            .flatten()
            .filter_map(|m| m.entries.get(&entry.key))
            .filter(|old| old.rel_path != entry.rel_path)
            .map(|old| repo_music.join(&old.rel_path))
            .collect();
            async move {
                let target = repo_music.join(&entry.rel_path);
                FileService::copy_atomic(&track.path, &target).await?;
                for old_path in old_paths {
                    FileService::remove_file_if_exists(&old_path).await?;
                }
                Ok(())
            }
        })
        .await?;

        apply_remote_deletes(prepared, |rel| {
            let path = repo_music.join(&rel);
            async move {
                FileService::remove_file_if_exists(&path).await?;
                Ok(())
            }
        })
        .await?;

        let devices_dir = git::repo_dir().join(".vortex").join("devices");
        tokio::fs::create_dir_all(&devices_dir).await?;
        let manifest_path = devices_dir.join(format!("{}.json", prepared.device_id));
        tokio::fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&new_local_manifest)?,
        )
        .await?;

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

        let new_remote_manifest = build_peer_manifest_after_actions(
            &prepared.remote_manifest,
            &prepared.plan.to_remote_write,
            &prepared.plan.to_remote_delete,
            prepared.merged_clock.clone(),
            now,
        );
        save_peer_base(prepared, new_remote_manifest, now)?;

        Ok(())
    }
}
