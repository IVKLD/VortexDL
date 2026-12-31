use crate::{
    devices::{DeviceError, adb, apply_target, enabled_targets, service::DeviceService},
    library::sync::LibrarySyncError,
};

impl DeviceService {
    async fn configured_connected_targets(&self) -> Result<Vec<(String, String)>, DeviceError> {
        let adb_settings = self.settings.read().await.adb.clone();
        let devices = adb::list_devices().await?;
        let targets = enabled_targets(&adb_settings, devices)
            .into_iter()
            .filter(|(_, remote_dir)| !remote_dir.trim().is_empty())
            .collect();
        Ok(targets)
    }

    pub async fn ensure_configured_player_connected(&self) -> Result<(), DeviceError> {
        if self.configured_connected_targets().await?.is_empty() {
            return Err(DeviceError::NoConnectedPlayer);
        }
        Ok(())
    }

    pub async fn sync_connected_players(&self) -> Result<Vec<String>, LibrarySyncError> {
        let targets = self.configured_connected_targets().await?;
        if targets.is_empty() {
            return Err(DeviceError::NoConnectedPlayer.into());
        }

        let mut synced = Vec::with_capacity(targets.len());
        for (device_id, remote_dir) in targets {
            tracing::info!("Syncing library to player: {device_id} -> {remote_dir}");
            let outcome = apply_target(&self.sync_service, &device_id, &remote_dir).await?;
            if outcome.is_conflicts() {
                return Err(DeviceError::SyncConflicts {
                    device_id,
                    conflicts: outcome.conflicts.len(),
                }
                .into());
            }
            synced.push(device_id);
        }
        Ok(synced)
    }
}
