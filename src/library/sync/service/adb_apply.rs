use std::{collections::HashSet, path::PathBuf};

use super::{
    LibrarySyncService, PreparedSync,
    adb::write_device_manifest,
    apply_plan::{
        apply_local_writes, apply_remote_deletes, apply_remote_writes, validate_rel_path,
    },
    helpers::{save_peer_base, update_sync_meta},
};
use crate::{
    devices::files,
    infra::{FileService, now_ms},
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
        tokio::fs::create_dir_all(&output_dir).await?;

        apply_local_writes(
            self,
            prepared,
            &local_tracks,
            &output_dir,
            |entry| Ok(format!("{root}/{}", entry.rel_path)),
            |remote, target| async move {
                let Some(target_str) = target.to_str() else {
                    return Ok(None);
                };
                files::pull_atomic(device, &remote, target_str).await?;
                Ok(Some(FileService::stats(&target).await?))
            },
        )
        .await?;

        // Apply local -> device changes.
        let mut dirs: Vec<String> = Vec::new();
        let mut seen_dirs: HashSet<String> = HashSet::new();
        for entry in &prepared.plan.to_remote_write {
            validate_rel_path(&entry.rel_path)?;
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
        apply_remote_writes(prepared, &local_tracks, |entry, track| {
            let root = root.clone();
            let device = device.to_string();
            let remote = format!("{root}/{}", entry.rel_path);
            let old_rels: Vec<String> = [
                Some(&prepared.remote_manifest),
                prepared.base_manifest.as_ref(),
            ]
            .into_iter()
            .flatten()
            .filter_map(|m| m.entries.get(&entry.key))
            .map(|old| old.rel_path.clone())
            .filter(|rel| rel != &entry.rel_path && is_safe_rel_path(rel))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
            async move {
                let Some(local) = track.path.to_str() else {
                    return Err(LibrarySyncError::MissingLocalFile(
                        track.path.to_string_lossy().into_owned(),
                    ));
                };
                files::push_atomic(&device, local, &remote).await?;
                for old_rel in old_rels {
                    let old_remote = format!("{root}/{old_rel}");
                    files::delete_file(&device, &old_remote).await?;
                    if let Some((parent, _)) = old_rel.split_once('/') {
                        let _ = files::delete_dir(&device, &format!("{root}/{parent}")).await;
                    }
                }
                Ok(())
            }
        })
        .await?;

        apply_remote_deletes(prepared, |rel| {
            let remote = format!("{root}/{rel}");
            let parent_dir = rel
                .split_once('/')
                .map(|(parent, _)| format!("{root}/{parent}"));
            let device = device.to_string();
            async move {
                files::delete_file(&device, &remote).await?;
                if let Some(dir) = parent_dir {
                    let _ = files::delete_dir(&device, &dir).await;
                }
                Ok(())
            }
        })
        .await?;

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
