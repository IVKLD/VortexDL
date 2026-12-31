use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{ManifestEntry, VectorClock, default_ssh_port};

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum Resolution {
    Local,
    Remote,
    Skip,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ConflictReason {
    BothModified,
    BothAdded,
    DeleteVsModify,
    ModifyVsDelete,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDto {
    pub key: String,
    pub artist: String,
    pub title: String,
    pub reason: ConflictReason,
    pub local: Option<ManifestEntry>,
    pub remote: Option<ManifestEntry>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlanDto {
    pub peer_id: String,
    pub peer_name: String,
    pub relation: String,
    pub has_base: bool,
    pub local_tracks: usize,
    pub remote_tracks: usize,
    pub to_local_write: usize,
    pub to_local_delete: usize,
    pub to_remote_write: usize,
    pub to_remote_delete: usize,
    pub conflicts: Vec<ConflictDto>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutcomeDto {
    pub status: String,
    pub pulled: u64,
    pub deleted_local: u64,
    pub pushed: u64,
    pub deleted_remote: u64,
    pub conflicts: Vec<ConflictDto>,
    pub message: String,
}

impl SyncOutcomeDto {
    pub const STATUS_APPLIED: &'static str = "applied";
    pub const STATUS_CONFLICTS: &'static str = "conflicts";

    pub fn is_conflicts(&self) -> bool {
        self.status == Self::STATUS_CONFLICTS
    }
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncApplyRequest {
    #[serde(default)]
    pub resolutions: BTreeMap<String, Resolution>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySyncStatusDto {
    pub device_id: String,
    pub device_name: String,
    pub clock: VectorClock,
    pub local_tracks: usize,
    pub invalid_tracks: usize,
    pub git: GitStatusDto,
    pub peers: Vec<PeerStatusDto>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusDto {
    pub enabled: bool,
    pub remote_url: String,
    pub branch: String,
    pub repo_initialized: bool,
    pub lfs_available: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PeerStatusDto {
    pub device_id: String,
    pub name: String,
    pub kind: String,
    pub tracks: usize,
    pub relation: String,
    pub updated_at: u64,
    pub last_synced_at: u64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyInfoDto {
    pub exists: bool,
    pub public_key: Option<String>,
    pub fingerprint: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct GenerateSshKeyRequest {
    pub regenerate: bool,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrustHostRequest {
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    pub fingerprint: String,
    #[serde(default)]
    pub replace: bool,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct GitConnectionTestRequest {
    pub remote_url: String,
    pub ssh_auth_mode: String,
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GitConnectionTestResult {
    /// ok | hostKeyRequired | hostKeyMismatch | error
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_fingerprint: Option<String>,
}
