use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    app::AppState,
    backup::{BackupAction, BackupError, BackupService, BackupTarget},
    events::{OperationEmitter, OperationKind},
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
) -> Result<Json<SnapshotResponse>, BackupError> {
    let snapshot = BackupService::create_snapshot(&state.settings).await?;
    let response = SnapshotResponse {
        sync_records_count: snapshot.synced_ids.len(),
    };
    Ok(Json(response))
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
    let (kind, label, phase) = match payload.action {
        BackupAction::Export => (
            OperationKind::BackupExport,
            "Exporting configuration",
            "Uploading configuration snapshot...",
        ),
        BackupAction::Import => (
            OperationKind::BackupImport,
            "Importing configuration",
            "Downloading configuration snapshot...",
        ),
    };
    let operation = OperationEmitter::for_kind(&state.events, kind, label);
    operation.start(phase);

    match BackupService::execute_target(&state.settings, &payload.provider, payload.action).await {
        Ok(()) => {
            operation.finish("Completed", 1, Some(1));
            Ok(StatusCode::OK)
        }
        Err(e) => {
            operation.fail(e.to_string());
            Err(e)
        }
    }
}
