use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    app::AppState,
    backup::{BackupAction, BackupError, BackupService, BackupTarget},
    downloader::{OperationProgress, ServerEvent},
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
    let (id, label, phase) = match payload.action {
        BackupAction::Export => (
            "backup-export",
            "Exporting configuration",
            "Uploading configuration snapshot...",
        ),
        BackupAction::Import => (
            "backup-import",
            "Importing configuration",
            "Downloading configuration snapshot...",
        ),
    };

    state.events.publish(ServerEvent::OperationProgress {
        operation: OperationProgress {
            id: id.to_string(),
            label: label.to_string(),
            phase: phase.to_string(),
            current: 0,
            total: None,
            done: false,
            error: None,
        },
    });

    match BackupService::execute_target(&state.settings, &payload.provider, payload.action).await {
        Ok(()) => {
            state.events.publish(ServerEvent::OperationProgress {
                operation: OperationProgress {
                    id: id.to_string(),
                    label: label.to_string(),
                    phase: "Completed".to_string(),
                    current: 1,
                    total: Some(1),
                    done: true,
                    error: None,
                },
            });
            Ok(StatusCode::OK)
        }
        Err(e) => {
            let msg = e.to_string();
            state.events.publish(ServerEvent::OperationProgress {
                operation: OperationProgress {
                    id: id.to_string(),
                    label: label.to_string(),
                    phase: msg.clone(),
                    current: 0,
                    total: None,
                    done: true,
                    error: Some(msg),
                },
            });
            Err(e)
        }
    }
}
