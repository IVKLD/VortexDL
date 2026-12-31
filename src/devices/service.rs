mod player_actions;

use crate::{
    devices::{
        adb, apply_target, enabled_targets,
        error::DeviceError,
        players,
        storage::{StorageInfo, get_device_storages},
    },
    library::sync::{LibrarySyncError, LibrarySyncService},
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct DeviceService {
    settings: SettingsManager,
    sync_service: LibrarySyncService,
}

impl DeviceService {
    pub fn new(settings: SettingsManager, sync_service: LibrarySyncService) -> Self {
        Self {
            settings,
            sync_service,
        }
    }

    pub async fn get_device_storages(&self, device: &str) -> Result<Vec<StorageInfo>, DeviceError> {
        let configured_path = self
            .settings
            .read()
            .await
            .adb
            .remote_music_dir_for(device)
            .map(str::to_string);
        get_device_storages(device, configured_path.as_deref()).await
    }

    pub async fn scan_all_players(&self) -> Result<(), DeviceError> {
        let devices = adb::list_devices().await?;
        if devices.is_empty() {
            tracing::info!("No connected ADB devices found.");
            return Ok(());
        }

        for id in &devices {
            tracing::info!("Scanning music library on device: {id}...");
            players::scan_device(id).await?;
            tracing::info!("Scan triggered successfully on device: {id}");
        }

        Ok(())
    }

    pub async fn sync_configured_players(&self) -> Result<(), LibrarySyncError> {
        let adb_settings = {
            let settings = self.settings.read().await;
            settings.adb.clone()
        };

        let devices = adb::list_devices().await?;
        if devices.is_empty() {
            tracing::info!("No connected ADB devices found.");
            return Ok(());
        }

        let targets: std::collections::HashMap<String, String> =
            enabled_targets(&adb_settings, devices.iter().cloned())
                .into_iter()
                .collect();
        let mut synced_any = false;
        for id in &devices {
            if let Some(remote_music_dir) = targets.get(id) {
                tracing::info!("Syncing with device: {} -> {}", id, remote_music_dir);
                let outcome = apply_target(&self.sync_service, id, remote_music_dir).await?;
                if outcome.is_conflicts() {
                    tracing::warn!(
                        "Library sync with {id} has {} conflict(s); resolve them in settings",
                        outcome.conflicts.len()
                    );
                }
                synced_any = true;
            } else {
                tracing::warn!(
                    "Device {} is connected but either disabled or not configured in settings.",
                    id
                );
            }
        }

        if !synced_any {
            tracing::info!("No configured and enabled ADB devices are currently connected.");
        }

        Ok(())
    }
}
