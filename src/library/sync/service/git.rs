use std::collections::BTreeMap;

use super::{LibrarySyncService, PeerInfo, PreparedSync};
use crate::{
    events::{OperationEmitter, OperationKind},
    library::sync::{
        error::LibrarySyncError,
        git,
        model::{
            LibraryManifest, Resolution, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto, merge_clock,
        },
    },
};

fn merge_peer_manifests(peers: &[LibraryManifest]) -> LibraryManifest {
    let mut merged = LibraryManifest {
        device_id: "git".to_string(),
        device_name: "Git".to_string(),
        ..Default::default()
    };
    for peer in peers {
        merged.clock = merge_clock(&merged.clock, &peer.clock);
        merged.updated_at = merged.updated_at.max(peer.updated_at);
        for (key, entry) in &peer.entries {
            let replace = match merged.entries.get(key) {
                None => true,
                Some(existing) => entry.updated_at > existing.updated_at,
            };
            if replace {
                let tomb_newer = merged
                    .tombstones
                    .get(key)
                    .is_some_and(|t| t.deleted_at > entry.updated_at);
                if !tomb_newer {
                    merged.tombstones.remove(key);
                    merged.entries.insert(key.clone(), entry.clone());
                }
            }
        }
        for (key, tomb) in &peer.tombstones {
            let entry_newer = merged
                .entries
                .get(key)
                .is_some_and(|e| e.updated_at >= tomb.deleted_at);
            if entry_newer {
                continue;
            }
            let replace = match merged.tombstones.get(key) {
                None => true,
                Some(existing) => tomb.deleted_at > existing.deleted_at,
            };
            if replace {
                merged.entries.remove(key);
                merged.tombstones.insert(key.clone(), tomb.clone());
            }
        }
    }
    merged
}

impl LibrarySyncService {
    async fn prepare_git(
        &self,
        resolutions: &BTreeMap<String, Resolution>,
    ) -> Result<PreparedSync, LibrarySyncError> {
        let sync_settings = self.settings.read().await.library_sync.clone();
        if sync_settings.remote_url.trim().is_empty() {
            return Err(LibrarySyncError::NotConfigured);
        }
        let branch = if sync_settings.branch.trim().is_empty() {
            "main".to_string()
        } else {
            sync_settings.branch.trim().to_string()
        };
        let remote_url = sync_settings.remote_url.trim().to_string();
        self.reconcile_local().await?;

        let has_remote = git::ensure_fetched(&remote_url, &branch, &sync_settings).await?;
        let remote_manifests = if has_remote {
            git::read_remote_manifests(&branch).await?
        } else {
            Vec::new()
        };
        let local = self.local_base().await?;
        let other_manifests: Vec<LibraryManifest> = remote_manifests
            .into_iter()
            .filter(|m| !m.device_id.is_empty() && m.device_id != local.meta.device_id)
            .collect();
        let remote_manifest = merge_peer_manifests(&other_manifests);
        self.assemble_prepared(
            local,
            remote_manifest,
            resolutions,
            PeerInfo {
                key: "git".to_string(),
                name: "Git".to_string(),
                kind: "git",
                branch,
                has_remote,
            },
        )
    }
    pub async fn plan_git(&self) -> Result<SyncPlanDto, LibrarySyncError> {
        let prepared = self.prepare_git(&BTreeMap::new()).await?;
        Ok(prepared.plan.to_dto())
    }

    pub async fn apply_git(
        &self,
        request: &SyncApplyRequest,
    ) -> Result<SyncOutcomeDto, LibrarySyncError> {
        let prepared = self.prepare_git(&request.resolutions).await?;
        let operation = OperationEmitter::for_kind(
            &self.events,
            OperationKind::GitLibrarySync,
            "Library sync (git)",
        );
        self.finish_apply(&operation, &prepared, self.apply_git_inner(&prepared))
            .await
    }
}
