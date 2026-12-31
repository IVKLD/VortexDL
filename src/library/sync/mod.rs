pub mod auth;
mod error;
pub mod git;
mod model;
pub mod plan;
mod service;
pub mod state;

pub use error::LibrarySyncError;
pub use model::{
    ConflictDto, ConflictReason, GenerateSshKeyRequest, GitConnectionTestRequest,
    GitConnectionTestResult, GitStatusDto, LibraryManifest, LibrarySyncStatusDto, ManifestEntry,
    PeerStatusDto, Resolution, SshKeyInfoDto, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto,
    Tombstone, TrustHostRequest, track_key_from_metadata,
};
pub use service::{LibrarySyncService, ReconcileSummary};
