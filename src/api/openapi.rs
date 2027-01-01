use utoipa::OpenApi;

use super::{
    handlers,
    handlers::{
        devices::sync::{PlayerSyncResponse, PullSyncRequest},
        settings::{
            diagnostics::TestSoundCloudRequest,
            sync::{SnapshotResponse, SyncRequest},
        },
    },
    types::{ApiStatus, DownloadRequest, DownloadStartResponse, TrackRecord},
};
use crate::{
    backup::{BackupAction, BackupTarget, WebDavBackupConfig},
    devices::{PullSyncResult, StorageInfo, StorageType},
    domain::{AudioFormat, TrackRestriction},
    events::{DownloadItem, DownloadStatus, MessageLevel},
    infra::{db::DeletedTrackRecord, net::ProxyHealthResult},
    library::{
        LibraryStats,
        sync::{
            ConflictDto, ConflictReason, GenerateSshKeyRequest, GitConnectionTestRequest,
            GitConnectionTestResult, GitStatusDto, LibraryManifest, LibrarySyncStatusDto,
            ManifestEntry, PeerStatusDto, Resolution, SshKeyInfoDto, SyncApplyRequest,
            SyncOutcomeDto, SyncPlanDto, Tombstone, TrustHostRequest,
        },
    },
    search::{
        PlaylistDetails, PlaylistResolveRequest, PlaylistSearchResponse, PlaylistSummary,
        SearchResponse, SearchTrackItem,
    },
    settings::{
        AdbDeviceSettings, AdbSettings, DownloadSettings, LibrarySyncSettings, NetworkSettings,
        SoundcloudSettings, SystemSettings, UserSettings, WebDavSettings,
    },
    stream::WaveformResponse,
};

// utoipa requires explicit handler paths and schema identifiers. Keep this
// list in sync with `build_router` in `api::mod` and the API DTOs/types.
#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::download::queue::start_download,
        handlers::download::player::start_player_download,
        handlers::download::direct::direct_download,
        handlers::download::queue::get_download_queue,
        handlers::download::queue::remove_from_queue,
        handlers::download::events::download_events,
        handlers::download::queue::get_syncing_urls,
        handlers::stream::stream_audio,
        handlers::stream::stream_probe,
        handlers::stream::stream_waveform,
        handlers::search::tracks::search_tracks,
        handlers::search::playlists::search_playlists,
        handlers::playlists::resolve_playlist,
        handlers::playlists::resolve_playlist_by_id,
        handlers::tracks::list::get_tracks,
        handlers::tracks::library::reindex_library,
        handlers::tracks::stats::get_library_stats,
        handlers::tracks::stats::clear_deleted_stats,
        handlers::tracks::manage::remove_tracks,
        handlers::devices::list::list_adb_devices,
        handlers::devices::ws::devices_ws,
        handlers::devices::list::get_device_storage_info,
        handlers::devices::sync::sync_adb_device,
        handlers::devices::sync::sync_connected_devices,
        handlers::devices::sync::pull_adb_device,
        handlers::devices::sync::plan_device_library_sync,
        handlers::devices::sync::apply_device_library_sync,
        handlers::devices::scan::scan_adb_device,
        handlers::library_sync::get_library_sync_status,
        handlers::library_sync::plan_git_library_sync,
        handlers::library_sync::apply_git_library_sync,
        handlers::library_sync::test_git_connection,
        handlers::library_sync::get_ssh_key,
        handlers::library_sync::generate_ssh_key,
        handlers::library_sync::trust_ssh_host,
        handlers::settings::config::get_settings,
        handlers::settings::config::update_settings,
        handlers::settings::sync::sync_handler,
        handlers::settings::sync::get_snapshot_handler,
        handlers::settings::diagnostics::test_soundcloud,
        handlers::settings::diagnostics::test_proxy_ws,
    ),
    components(
        schemas(
            // API DTOs
            ApiStatus,
            AudioFormat,
            DownloadRequest,
            DownloadStartResponse,
            TrackRecord,
            LibraryStats,
            DeletedTrackRecord,

            // Settings
            UserSettings,
            SoundcloudSettings,
            DownloadSettings,
            AdbSettings,
            AdbDeviceSettings,
            NetworkSettings,
            SystemSettings,
            WebDavSettings,
            LibrarySyncSettings,

            // Library Sync
            LibrarySyncStatusDto,
            GitStatusDto,
            PeerStatusDto,
            LibraryManifest,
            ManifestEntry,
            Tombstone,
            ConflictDto,
            ConflictReason,
            Resolution,
            SyncApplyRequest,
            SyncPlanDto,
            SyncOutcomeDto,
            GenerateSshKeyRequest,
            GitConnectionTestRequest,
            GitConnectionTestResult,
            SshKeyInfoDto,
            TrustHostRequest,

            // Storage & ADB
            StorageInfo,
            PlayerSyncResponse,
            PullSyncRequest,
            PullSyncResult,
            StorageType,

            // Download Manager
            DownloadItem,
            DownloadStatus,
            MessageLevel,

            // Diagnostics & Sync
            ProxyHealthResult,
            SnapshotResponse,
            SyncRequest,
            TestSoundCloudRequest,

            // Backup
            BackupAction,
            BackupTarget,
            WebDavBackupConfig,

            // Search, Playlists & Tracks
            SearchResponse,
            SearchTrackItem,
            TrackRestriction,
            PlaylistSummary,
            PlaylistDetails,
            PlaylistSearchResponse,
            PlaylistResolveRequest,
            WaveformResponse,
        )
    ),
    tags(
        (name = "VortexDL", description = "VortexDL REST API")
    )
)]
pub(super) struct ApiDoc;
