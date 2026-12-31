use axum::{Json, extract::State, http::StatusCode};

use crate::{
    app::AppState,
    library::sync::{
        GenerateSshKeyRequest, GitConnectionTestRequest, GitConnectionTestResult, LibrarySyncError,
        LibrarySyncStatusDto, SshKeyInfoDto, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto,
        TrustHostRequest,
        auth::{self},
    },
};

#[utoipa::path(
    method(get),
    path = "/api/library-sync/status",
    responses(
        (status = 200, description = "Library synchronization status", body = LibrarySyncStatusDto)
    )
)]
pub async fn get_library_sync_status(
    State(state): State<AppState>,
) -> Result<Json<LibrarySyncStatusDto>, LibrarySyncError> {
    let status = state.library_sync_service.status().await?;
    Ok(Json(status))
}

#[utoipa::path(
    method(post),
    path = "/api/library-sync/git/plan",
    responses(
        (status = 200, description = "Plan git library synchronization", body = SyncPlanDto)
    )
)]
pub async fn plan_git_library_sync(
    State(state): State<AppState>,
) -> Result<Json<SyncPlanDto>, LibrarySyncError> {
    let plan = state.library_sync_service.plan_git().await?;
    Ok(Json(plan))
}

#[utoipa::path(
    method(post),
    path = "/api/library-sync/git/apply",
    request_body = SyncApplyRequest,
    responses(
        (status = 200, description = "Apply git library synchronization", body = SyncOutcomeDto)
    )
)]
pub async fn apply_git_library_sync(
    State(state): State<AppState>,
    Json(body): Json<SyncApplyRequest>,
) -> Result<Json<SyncOutcomeDto>, LibrarySyncError> {
    let outcome = state.library_sync_service.apply_git(&body).await?;
    Ok(Json(outcome))
}

#[utoipa::path(
    method(post),
    path = "/api/library-sync/test",
    request_body = GitConnectionTestRequest,
    responses(
        (status = 200, description = "Test git remote connection", body = GitConnectionTestResult)
    )
)]
pub async fn test_git_connection(
    Json(body): Json<GitConnectionTestRequest>,
) -> Result<Json<GitConnectionTestResult>, LibrarySyncError> {
    let result = auth::test_connection(&body).await?;
    Ok(Json(result))
}

#[utoipa::path(
    method(get),
    path = "/api/library-sync/ssh/key",
    responses(
        (status = 200, description = "VortexDL SSH key info", body = SshKeyInfoDto)
    )
)]
pub async fn get_ssh_key() -> Result<Json<SshKeyInfoDto>, LibrarySyncError> {
    let info = auth::app_key_info()?;
    Ok(Json(info))
}

#[utoipa::path(
    method(post),
    path = "/api/library-sync/ssh/key",
    request_body = GenerateSshKeyRequest,
    responses(
        (status = 200, description = "Generate VortexDL SSH key", body = SshKeyInfoDto)
    )
)]
pub async fn generate_ssh_key(
    Json(body): Json<GenerateSshKeyRequest>,
) -> Result<Json<SshKeyInfoDto>, LibrarySyncError> {
    let info = auth::generate_app_key(body.regenerate).await?;
    Ok(Json(info))
}

#[utoipa::path(
    method(post),
    path = "/api/library-sync/ssh/trust",
    request_body = TrustHostRequest,
    responses(
        (status = 204, description = "SSH host key trusted")
    )
)]
pub async fn trust_ssh_host(
    Json(body): Json<TrustHostRequest>,
) -> Result<StatusCode, LibrarySyncError> {
    let TrustHostRequest {
        host,
        port,
        fingerprint,
        replace,
    } = body;
    auth::trust_host(&host, port, &fingerprint, replace).await?;
    Ok(StatusCode::NO_CONTENT)
}
