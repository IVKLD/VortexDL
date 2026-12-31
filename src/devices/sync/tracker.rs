use std::time::Duration;

use tokio::task::JoinHandle;

use crate::{
    devices::{adb, apply_target, enabled_targets, error::DeviceError, registry},
    events::ServerEvent,
    infra::EventBus,
    library::{LibraryService, sync::LibrarySyncService},
    settings::SettingsManager,
};

pub fn init_device_tracker(library: LibraryService, settings: SettingsManager, events: EventBus) {
    tokio::spawn(async move {
        let mut tracker_task: Option<JoinHandle<Result<(), DeviceError>>> = None;
        let mut adb_available = true;
        let mut settings_rx = settings.subscribe_changes();

        loop {
            if adb_available {
                if tracker_task.is_none() {
                    let lib = library.clone();
                    let cfg = settings.clone();
                    let ev = events.clone();
                    tracker_task = Some(tokio::spawn(async move {
                        run_device_tracker(lib, cfg, ev).await
                    }));
                }
            } else if let Some(handle) = tracker_task.take() {
                handle.abort();
                registry::clear_connected_devices();
            }

            tokio::select! {
                res = async {
                    match tracker_task.as_mut() {
                        Some(h) => h.await,
                        None => std::future::pending().await,
                    }
                } => {
                    tracker_task = None;
                    match res {
                        Ok(Ok(())) => {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                        Ok(Err(DeviceError::NotAvailable)) => {
                            tracing::warn!(
                                "ADB binary not found, disabling automatic device tracking until settings update"
                            );
                            adb_available = false;
                        }
                        Ok(Err(e)) => {
                            tracing::warn!("ADB tracker task ended with error: {e}");
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                        Err(e) => {
                            if !e.is_cancelled() {
                                tracing::warn!("ADB tracker task panicked: {e}");
                                tokio::time::sleep(Duration::from_secs(2)).await;
                            }
                        }
                    }
                }
                res = settings_rx.changed() => {
                    if res.is_ok() {
                        adb_available = true;
                    } else {
                        break;
                    }
                }
            }
        }
    });
}

async fn run_device_tracker(
    library: LibraryService,
    settings: SettingsManager,
    events: EventBus,
) -> Result<(), DeviceError> {
    let mut stream = adb::subscribe_track_devices().await?;
    tracing::info!("Successfully connected to ADB server and subscribed to device tracking");

    loop {
        let current = adb::read_device_list_update(&mut stream).await?;

        let adb_settings = {
            let s = settings.read().await;
            s.adb.clone()
        };

        let (connected_diff, disconnected_diff) = registry::update_connected_state(&current);

        for id in connected_diff {
            tracing::info!("ADB device connected: {id}");
            if adb_settings.auto_sync
                && let Some(cfg) = adb_settings.find_enabled_device(&id)
            {
                let remote_dir = cfg.remote_music_dir.trim();
                if remote_dir.trim_matches('/').is_empty() {
                    tracing::warn!("ADB device {id}: empty remoteMusicDir; skipping auto sync");
                    continue;
                }
                spawn_sync(
                    id,
                    remote_dir.to_string(),
                    library.clone(),
                    settings.clone(),
                    events.clone(),
                );
            }
        }

        for id in disconnected_diff {
            tracing::info!("ADB device disconnected: {id}");
        }
    }
}

pub async fn sync_connected(library: LibraryService, settings: SettingsManager, events: EventBus) {
    let adb_settings = {
        let s = settings.read().await;
        if !s.adb.auto_sync {
            return;
        }
        s.adb.clone()
    };

    let connected = registry::get_connected_devices();
    for (device_id, remote_music_dir) in enabled_targets(&adb_settings, connected) {
        spawn_sync(
            device_id,
            remote_music_dir,
            library.clone(),
            settings.clone(),
            events.clone(),
        );
    }
}

fn spawn_sync(
    device_id: String,
    remote_music_dir: String,
    library: LibraryService,
    settings: SettingsManager,
    events: EventBus,
) {
    tokio::spawn(async move {
        let service = LibrarySyncService::new(library, settings, events.clone());
        match apply_target(&service, &device_id, &remote_music_dir).await {
            Ok(outcome) if outcome.is_conflicts() => {
                let error = DeviceError::SyncConflicts {
                    device_id: device_id.clone(),
                    conflicts: outcome.conflicts.len(),
                };
                let message = error.to_string();
                tracing::error!("{message}");
                events.publish(ServerEvent::Error { message });
            }
            Ok(outcome) => {
                tracing::info!("ADB device {device_id} library sync: {}", outcome.message);
            }
            Err(e) => {
                let message = format!("ADB device {device_id} sync failed: {e}");
                tracing::error!("{message}");
                events.publish(ServerEvent::Error { message });
            }
        }
    });
}
