use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    app::AppState,
    backup::{BackupAction, BackupError, BackupService, BackupTarget},
};

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest {
    pub provider: BackupTarget,
    pub action: BackupAction,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotResponse {
    pub sync_records_count: usize,
}

#[utoipa::path(
    method(get),
    path = "/api/settings/sync/snapshot",
    responses(
        (status = 200, description = "Get snapshot metadata", body = SnapshotResponse)
    )
)]
pub async fn get_snapshot_handler(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, BackupError> {
    let snapshot = BackupService::create_snapshot(&state.settings).await?;
    let response = SnapshotResponse {
        sync_records_count: snapshot.synced_ids.len(),
    };
    Ok((StatusCode::OK, Json(response)))
}

#[utoipa::path(
    method(post),
    path = "/api/settings/sync",
    request_body = SyncRequest,
    responses(
        (status = 200, description = "Sync operation completed successfully")
    )
)]
pub async fn sync_handler(
    State(state): State<AppState>,
    Json(payload): Json<SyncRequest>,
) -> Result<StatusCode, BackupError> {
    BackupService::execute_target(&state.settings, &payload.provider, payload.action).await?;
    Ok(StatusCode::OK)
}
