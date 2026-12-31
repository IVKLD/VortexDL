use crate::{
    devices::{DeviceError, service::DeviceService},
    library::sync::{LibrarySyncService, SyncApplyRequest},
};

impl DeviceService {
    async fn configured_connected_targets(&self) -> Result<Vec<(String, String)>, DeviceError> {
        let adb_settings = self.settings.read().await.adb.clone();
        let devices = self.list_devices().await?;
        let targets = devices
            .into_iter()
            .filter_map(|id| {
                adb_settings
                    .find_enabled_device(&id)
                    .filter(|cfg| !cfg.remote_music_dir.trim().is_empty())
                    .map(|cfg| (id, cfg.remote_music_dir.clone()))
            })
            .collect();
        Ok(targets)
    }

    pub async fn ensure_configured_player_connected(&self) -> Result<(), DeviceError> {
        if self.configured_connected_targets().await?.is_empty() {
            return Err(DeviceError::NoConnectedPlayer);
        }
        Ok(())
    }

    pub async fn sync_connected_players(&self) -> Result<Vec<String>, DeviceError> {
        let targets = self.configured_connected_targets().await?;
        if targets.is_empty() {
            return Err(DeviceError::NoConnectedPlayer);
        }

        let sync_service = LibrarySyncService::new(
            self.library.clone(),
            self.settings.clone(),
            self.events.clone(),
        );
        let mut synced = Vec::with_capacity(targets.len());
        for (device_id, remote_dir) in targets {
            tracing::info!("Syncing library to player: {device_id} -> {remote_dir}");
            let outcome = sync_service
                .apply_adb(&device_id, &remote_dir, &SyncApplyRequest::default())
                .await
                .map_err(|e| DeviceError::LibrarySyncFailed(e.to_string()))?;
            if outcome.status == "conflicts" {
                return Err(DeviceError::LibrarySyncFailed(format!(
                    "Library sync with {device_id} has {} unresolved conflict(s)",
                    outcome.conflicts.len()
                )));
            }
            synced.push(device_id);
        }
        Ok(synced)
    }
}
