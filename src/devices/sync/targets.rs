use crate::{
    library::sync::{LibrarySyncError, LibrarySyncService, SyncApplyRequest, SyncOutcomeDto},
    settings::AdbSettings,
};

pub(crate) fn enabled_targets(
    adb_settings: &AdbSettings,
    devices: impl IntoIterator<Item = String>,
) -> Vec<(String, String)> {
    devices
        .into_iter()
        .filter_map(|device_id| {
            let cfg = adb_settings.find_enabled_device(&device_id)?;
            let remote_dir = cfg.remote_music_dir.trim();
            if remote_dir.trim_matches('/').is_empty() {
                tracing::warn!("ADB device {device_id}: empty remoteMusicDir; skipping sync");
                return None;
            }
            Some((device_id, remote_dir.to_string()))
        })
        .collect()
}

pub(crate) async fn apply_target(
    service: &LibrarySyncService,
    device_id: &str,
    remote_music_dir: &str,
) -> Result<SyncOutcomeDto, LibrarySyncError> {
    service
        .apply_adb(device_id, remote_music_dir, &SyncApplyRequest::default())
        .await
}
