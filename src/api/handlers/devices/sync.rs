use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    app::AppState,
    devices::{DeviceError, PullSyncResult},
    library::sync::{LibrarySyncError, SyncApplyRequest, SyncOutcomeDto},
};

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct PullSyncRequest {
    #[serde(default)]
    pub mirror: bool,
}

async fn resolve_remote_music_dir(
    state: &AppState,
    device_id: &str,
) -> Result<String, DeviceError> {
    let settings = state.settings.read().await;
    let device_cfg = settings
        .adb
        .devices
        .iter()
        .find(|d| d.device_id == device_id);

    match device_cfg {
        Some(cfg) if !cfg.remote_music_dir.is_empty() => Ok(cfg.remote_music_dir.clone()),
        _ => Err(DeviceError::NotConfigured),
    }
}

#[utoipa::path(
    method(post),
    path = "/api/devices/{device_id}/sync",
    params(
        ("device_id" = String, Path, description = "ADB Device ID")
    ),
    responses(
        (status = 200, description = "Sync completed successfully")
    )
)]
pub async fn sync_adb_device(
    Path(device_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<SyncOutcomeDto>, LibrarySyncError> {
    let remote_music_dir = resolve_remote_music_dir(&state, &device_id)
        .await
        .map_err(LibrarySyncError::Device)?;

    let outcome = state
        .library_sync_service()
        .apply_adb(&device_id, &remote_music_dir, &SyncApplyRequest::default())
        .await?;
    Ok(Json(outcome))
}

#[utoipa::path(
    method(post),
    path = "/api/devices/{device_id}/pull",
    params(
        ("device_id" = String, Path, description = "ADB Device ID")
    ),
    request_body = PullSyncRequest,
    responses(
        (status = 200, description = "Pull completed successfully", body = PullSyncResult)
    )
)]
pub async fn pull_adb_device(
    Path(device_id): Path<String>,
    State(state): State<AppState>,
    Json(body): Json<PullSyncRequest>,
) -> Result<Json<PullSyncResult>, DeviceError> {
    let remote_music_dir = resolve_remote_music_dir(&state, &device_id).await?;

    let result = state
        .device_service()
        .pull_from_device(&device_id, &remote_music_dir, body.mirror)
        .await?;
    Ok(Json(result))
}
