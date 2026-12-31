use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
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
    state
        .settings
        .read()
        .await
        .adb
        .remote_music_dir_for(device_id)
        .map(str::to_string)
        .ok_or(DeviceError::NotConfigured)
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSyncResponse {
    pub devices: Vec<String>,
    pub message: String,
}

#[utoipa::path(
    method(post),
    path = "/api/devices/sync",
    responses(
        (status = 200, description = "Library synced to all connected configured ADB players", body = PlayerSyncResponse),
        (status = 409, description = "No configured and enabled ADB player is connected")
    )
)]
pub async fn sync_connected_devices(
    State(state): State<AppState>,
) -> Result<Json<PlayerSyncResponse>, DeviceError> {
    let devices = state.device_service().sync_connected_players().await?;
    let message = format!(
        "Synced library to {} player(s): {}",
        devices.len(),
        devices.join(", ")
    );
    Ok(Json(PlayerSyncResponse { devices, message }))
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
