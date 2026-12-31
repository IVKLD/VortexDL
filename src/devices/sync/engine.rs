use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

mod local_rel_key;
mod pull;

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct PullSyncResult {
    pub pulled: u64,
    pub deleted: u64,
    pub failed: u64,
}

pub use pull::pull_from_device;
