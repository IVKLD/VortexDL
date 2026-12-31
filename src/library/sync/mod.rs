pub mod auth;
mod error;
pub mod git;
mod locks;
mod model;
pub mod plan;
mod service;
pub mod state;

pub use error::LibrarySyncError;
pub(crate) use locks::{lock_device, lock_git};
pub(crate) use model::canonical_rel_path;
pub use model::{
    ConflictDto, ConflictReason, GenerateSshKeyRequest, GitConnectionTestRequest,
    GitConnectionTestResult, GitStatusDto, LibraryManifest, LibrarySyncStatusDto, ManifestEntry,
    PeerStatusDto, Resolution, SshKeyInfoDto, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto,
    Tombstone, TrustHostRequest, track_key_from_metadata,
};
pub use service::{LibrarySyncService, ReconcileSummary};
