use std::collections::BTreeMap;

use super::{LibrarySyncService, PeerInfo, PreparedSync};
use crate::{
    devices::{DeviceError, adb, files},
    events::{OperationEmitter, OperationKind},
    infra::FileService,
    library::sync::{
        error::LibrarySyncError,
        lock_device,
        model::{LibraryManifest, Resolution, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto},
        state,
    },
};

const MANIFEST_ABSENT_MARKER: &str = "__VORTEX_NO_MANIFEST__";

fn device_manifest_path(remote_dir: &str) -> String {
    format!("{}/.vortex/manifest.json", remote_dir.trim_end_matches('/'))
}

fn validate_remote_dir(remote_dir: &str) -> Result<(), LibrarySyncError> {
    if remote_dir.trim().trim_matches('/').is_empty() {
        return Err(DeviceError::NotConfigured.into());
    }
    Ok(())
}

pub(super) async fn read_device_manifest(
    device: &str,
    remote_dir: &str,
) -> Result<Option<LibraryManifest>, LibrarySyncError> {
    let path = device_manifest_path(remote_dir);
    let cmd = format!(
        "if [ -e {p} ]; then cat {p}; else printf '%s' '{MANIFEST_ABSENT_MARKER}'; fi",
        p = adb::shell_escape(&path)
    );
    let out = adb::exec_shell(device, &cmd).await?;
    let trimmed = out.trim();
    if trimmed == MANIFEST_ABSENT_MARKER {
        return Ok(None);
    }
    let manifest = serde_json::from_str::<LibraryManifest>(trimmed)
        .map_err(|e| LibrarySyncError::InvalidManifest(e.to_string()))?;
    Ok(Some(manifest))
}

pub(super) async fn write_device_manifest(
    device: &str,
    remote_dir: &str,
    manifest: &LibraryManifest,
) -> Result<(), LibrarySyncError> {
    let dir = format!("{}/.vortex", remote_dir.trim_end_matches('/'));
    files::ensure_dir(device, &dir).await?;
    let tmp = FileService::unique_temp_path("vortexdl-manifest", ".json");
    let json = serde_json::to_string_pretty(manifest)?;
    tokio::fs::write(&tmp, json).await?;
    let remote = device_manifest_path(remote_dir);
    let result = files::push_atomic(device, &tmp.to_string_lossy(), &remote).await;
    let _ = tokio::fs::remove_file(&tmp).await;
    result.map_err(LibrarySyncError::from)
}

impl LibrarySyncService {
    async fn prepare_adb(
        &self,
        device: &str,
        remote_dir: &str,
        resolutions: &BTreeMap<String, Resolution>,
    ) -> Result<PreparedSync, LibrarySyncError> {
        self.reconcile_local().await?;
        let local = self.local_base().await?;
        let peer_key = format!("adb:{device}");
        let base = state::load_peer(&peer_key)?.and_then(|p| p.last_manifest);
        let base_has_state = base
            .as_ref()
            .is_some_and(|b| !b.entries.is_empty() || !b.tombstones.is_empty());
        let mut remote_manifest = match read_device_manifest(device, remote_dir).await? {
            Some(manifest) => manifest,
            None if base_has_state => {
                return Err(LibrarySyncError::RemoteManifestMissing(
                    remote_dir.to_string(),
                ));
            }
            None => LibraryManifest {
                device_id: peer_key.clone(),
                device_name: device.to_string(),
                ..Default::default()
            },
        };
        if remote_manifest.entries.is_empty()
            && remote_manifest.tombstones.is_empty()
            && base_has_state
        {
            return Err(LibrarySyncError::RemoteManifestMissing(
                remote_dir.to_string(),
            ));
        }
        if remote_manifest.device_id.is_empty() {
            remote_manifest.device_id = peer_key.clone();
        }
        if remote_manifest.device_name.is_empty() {
            remote_manifest.device_name = device.to_string();
        }
        self.assemble_prepared(
            local,
            remote_manifest,
            resolutions,
            PeerInfo {
                key: peer_key,
                name: device.to_string(),
                kind: "adb",
                branch: String::new(),
                has_remote: false,
            },
        )
    }
    pub async fn plan_adb(
        &self,
        device: &str,
        remote_dir: &str,
    ) -> Result<SyncPlanDto, LibrarySyncError> {
        validate_remote_dir(remote_dir)?;
        let _guard = lock_device(device).await;
        let prepared = self
            .prepare_adb(device, remote_dir, &BTreeMap::new())
            .await?;
        Ok(prepared.plan.to_dto())
    }

    pub async fn apply_adb(
        &self,
        device: &str,
        remote_dir: &str,
        request: &SyncApplyRequest,
    ) -> Result<SyncOutcomeDto, LibrarySyncError> {
        validate_remote_dir(remote_dir)?;
        let _guard = lock_device(device).await;
        let prepared = self
            .prepare_adb(device, remote_dir, &request.resolutions)
            .await?;
        let operation = OperationEmitter::for_scope(
            &self.events,
            OperationKind::AdbLibrarySync,
            device,
            format!("Syncing library with {device}"),
        );
        self.finish_apply(
            &operation,
            &prepared,
            self.apply_adb_inner(device, remote_dir, &prepared),
        )
        .await
    }
}
