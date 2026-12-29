use std::collections::HashSet;

use crate::{
    devices::{
        adb,
        error::DeviceError,
        players,
        storage::{StorageInfo, StorageType, device_dir_exists, get_device_storages},
        sync::{self, PullSyncResult},
    },
    infra::EventBus,
    library::{
        LibraryService,
        sync::{LibrarySyncService, SyncApplyRequest},
    },
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct DeviceService {
    library: LibraryService,
    settings: SettingsManager,
    events: EventBus,
}

impl DeviceService {
    pub fn new(library: LibraryService, settings: SettingsManager, events: EventBus) -> Self {
        Self {
            library,
            settings,
            events,
        }
    }

    pub async fn list_devices(&self) -> Result<HashSet<String>, DeviceError> {
        adb::list_devices().await
    }

    pub async fn get_device_storages(&self, device: &str) -> Result<Vec<StorageInfo>, DeviceError> {
        let mut storages = get_device_storages(device).await?;

        let configured_path = {
            let settings = self.settings.read().await;
            settings
                .adb
                .devices
                .iter()
                .find(|d| d.device_id == device)
                .map(|d| d.remote_music_dir.clone())
        };

        if let Some(custom_path) = configured_path
            && !custom_path.is_empty()
            && !storages
                .iter()
                .any(|s| s.path.eq_ignore_ascii_case(&custom_path))
            && device_dir_exists(device, &custom_path).await
        {
            let is_sd = custom_path.contains("/storage/") && !custom_path.contains("/emulated/");
            storages.insert(
                0,
                StorageInfo {
                    name: format!("Configured ({custom_path})"),
                    path: custom_path,
                    storage_type: if is_sd {
                        StorageType::SdCard
                    } else {
                        StorageType::Internal
                    },
                },
            );
        }

        Ok(storages)
    }

    pub async fn sync_device(
        &self,
        device: &str,
        remote_dir: &str,
        force: bool,
    ) -> Result<(), DeviceError> {
        sync::sync_device(
            device,
            remote_dir,
            self.library.clone(),
            force,
            &self.events,
        )
        .await
    }

    pub async fn pull_from_device(
        &self,
        device: &str,
        remote_dir: &str,
        mirror: bool,
    ) -> Result<PullSyncResult, DeviceError> {
        sync::pull_from_device(
            device,
            remote_dir,
            self.library.clone(),
            self.settings.clone(),
            mirror,
            &self.events,
        )
        .await
    }

    pub async fn scan_device(&self, device: &str) -> Result<(), DeviceError> {
        players::scan_device(device).await
    }

    pub async fn scan_all_players(&self) -> Result<(), DeviceError> {
        let devices = self.list_devices().await?;
        if devices.is_empty() {
            tracing::info!("No connected ADB devices found.");
            return Ok(());
        }

        for id in &devices {
            tracing::info!("Scanning music library on device: {id}...");
            self.scan_device(id).await?;
            tracing::info!("Scan triggered successfully on device: {id}");
        }

        Ok(())
    }

    pub async fn sync_configured_players(&self) -> Result<(), DeviceError> {
        let adb_settings = {
            let settings = self.settings.read().await;
            settings.adb.clone()
        };

        let devices = self.list_devices().await?;
        if devices.is_empty() {
            tracing::info!("No connected ADB devices found.");
            return Ok(());
        }

        let sync_service = LibrarySyncService::new(
            self.library.clone(),
            self.settings.clone(),
            self.events.clone(),
        );
        let mut synced_any = false;
        for id in &devices {
            if let Some(cfg) = adb_settings.find_enabled_device(id) {
                tracing::info!("Syncing with device: {} -> {}", id, cfg.remote_music_dir);
                let outcome = sync_service
                    .apply_adb(id, &cfg.remote_music_dir, &SyncApplyRequest::default())
                    .await
                    .map_err(|e| DeviceError::LibrarySyncFailed(e.to_string()))?;
                if outcome.status == "conflicts" {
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

    pub async fn sync_connected(&self) {
        sync::sync_connected(
            self.library.clone(),
            self.settings.clone(),
            self.events.clone(),
        )
        .await;
    }

    pub fn init_tracker(&self) {
        sync::init_device_tracker(
            self.library.clone(),
            self.settings.clone(),
            self.events.clone(),
        );
    }
}
