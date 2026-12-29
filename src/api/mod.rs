pub mod errors;
pub mod handlers;
pub mod static_files;
pub mod types;

use std::{io, net::SocketAddr};

use axum::{
    Router,
    extract::Request,
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, post},
    serve,
};
use handlers::{
    devices::{
        PullSyncRequest, devices_ws, get_device_storage_info, list_adb_devices, pull_adb_device,
        scan_adb_device, sync_adb_device,
    },
    download::{
        direct_download, download_events, get_download_queue, get_syncing_urls, remove_from_queue,
        start_download,
    },
    library_sync::{
        apply_device_library_sync, apply_git_library_sync, generate_ssh_key,
        get_library_sync_status, get_ssh_key, plan_device_library_sync, plan_git_library_sync,
        test_git_connection, trust_ssh_host,
    },
    playlists::resolve_playlist,
    search::{search_playlists, search_tracks},
    settings::{
        config::{get_settings, update_settings},
        diagnostics::{ProxyTestResult, TestSoundCloudRequest, test_proxy_ws, test_soundcloud},
        sync::{SnapshotResponse, SyncRequest, get_snapshot_handler, sync_handler},
    },
    stream::{stream_audio, stream_probe, stream_waveform},
    tracks::{
        LibraryStatsResponse, clear_deleted_stats, get_library_stats, get_tracks, reindex_library,
        remove_tracks,
    },
};
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;
use types::{ApiStatus, DownloadRequest, DownloadStartResponse, TrackRecord};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    app::AppState,
    backup::{BackupAction, BackupTarget, WebDavBackupConfig},
    cli::Args,
    devices::{PullSyncResult, StorageInfo, StorageType},
    domain::AudioFormat,
    downloader::{DownloadItem, DownloadStatus, MessageLevel},
    infra::db::DeletedTrackRecord,
    library::sync::{
        ConflictDto, GenerateSshKeyRequest, GitConnectionTestRequest, GitConnectionTestResult,
        GitStatusDto, LibraryManifest, LibrarySyncStatusDto, ManifestEntry, PeerStatusDto,
        Resolution, SshKeyInfoDto, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto, TrustHostRequest,
        model::{ConflictReason, Tombstone},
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

#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::download::queue::start_download,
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
        handlers::tracks::list::get_tracks,
        handlers::tracks::library::reindex_library,
        handlers::tracks::stats::get_library_stats,
        handlers::tracks::stats::clear_deleted_stats,
        handlers::tracks::manage::remove_tracks,
        handlers::devices::list::list_adb_devices,
        handlers::devices::ws::devices_ws,
        handlers::devices::list::get_device_storage_info,
        handlers::devices::sync::sync_adb_device,
        handlers::devices::sync::pull_adb_device,
        handlers::devices::scan::scan_adb_device,
        handlers::library_sync::get_library_sync_status,
        handlers::library_sync::plan_git_library_sync,
        handlers::library_sync::apply_git_library_sync,
        handlers::library_sync::test_git_connection,
        handlers::library_sync::get_ssh_key,
        handlers::library_sync::generate_ssh_key,
        handlers::library_sync::trust_ssh_host,
        handlers::library_sync::plan_device_library_sync,
        handlers::library_sync::apply_device_library_sync,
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
            LibraryStatsResponse,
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
            PullSyncRequest,
            PullSyncResult,
            StorageType,

            // Download Manager
            DownloadItem,
            DownloadStatus,
            MessageLevel,

            // Diagnostics & Sync
            ProxyTestResult,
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
struct ApiDoc;

pub async fn run_server(state: AppState, args: &Args) -> io::Result<()> {
    let router = build_router(state, args.serve);
    let addr = SocketAddr::new(args.host, args.port);
    let listener = TcpListener::bind(addr).await?;

    tracing::info!("VortexDL running on http://{}", addr);
    serve(listener, router).await?;
    Ok(())
}

pub fn build_router(state: AppState, embed_frontend: bool) -> Router {
    let api_routes = Router::new()
        .route("/stream/{id}", get(stream_audio))
        .route("/stream/{id}/probe", get(stream_probe))
        .route("/stream/{id}/waveform", get(stream_waveform))
        .nest("/download", download_routes())
        .nest("/downloads", tracks_routes())
        .nest("/library", library_routes())
        .nest("/library-sync", library_sync_routes())
        .nest("/playlists", playlist_routes())
        .nest("/search", search_routes())
        .nest("/devices", devices_routes())
        .nest("/settings", settings_routes());

    let router = Router::new()
        .nest("/api", api_routes)
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .with_state(state);

    let router = if embed_frontend {
        router.fallback(static_files::static_handler)
    } else {
        router
    };

    router
        .layer(CorsLayer::permissive())
        .layer(middleware::from_fn(no_cache))
}

async fn no_cache(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-cache, must-revalidate, max-age=0"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(header::EXPIRES, HeaderValue::from_static("0"));
    response
}

fn download_routes() -> Router<AppState> {
    Router::new()
        .route("/", post(start_download))
        .route("/direct", get(direct_download))
        .route("/queue", get(get_download_queue))
        .route("/queue/{id}", delete(remove_from_queue))
        .route("/events", get(download_events))
        .route("/syncing", get(get_syncing_urls))
}

fn tracks_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(get_tracks).delete(remove_tracks))
        .route("/stats", get(get_library_stats).delete(clear_deleted_stats))
}

fn library_routes() -> Router<AppState> {
    Router::new().route("/reindex", post(reindex_library))
}

fn library_sync_routes() -> Router<AppState> {
    Router::new()
        .route("/status", get(get_library_sync_status))
        .route("/git/plan", post(plan_git_library_sync))
        .route("/git/apply", post(apply_git_library_sync))
        .route("/test", post(test_git_connection))
        .route("/ssh/key", get(get_ssh_key).post(generate_ssh_key))
        .route("/ssh/trust", post(trust_ssh_host))
}

fn search_routes() -> Router<AppState> {
    Router::new()
        .route("/tracks", get(search_tracks))
        .route("/playlists", get(search_playlists))
}

fn playlist_routes() -> Router<AppState> {
    Router::new().route("/resolve", post(resolve_playlist))
}

fn devices_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_adb_devices))
        .route("/ws", get(devices_ws))
        .route("/{device_id}/storage", get(get_device_storage_info))
        .route("/{device_id}/sync", post(sync_adb_device))
        .route("/{device_id}/sync/plan", post(plan_device_library_sync))
        .route("/{device_id}/sync/apply", post(apply_device_library_sync))
        .route("/{device_id}/pull", post(pull_adb_device))
        .route("/{device_id}/scan", post(scan_adb_device))
}

fn settings_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(get_settings).post(update_settings))
        .route("/sync", post(sync_handler))
        .route("/sync/snapshot", get(get_snapshot_handler))
        .route("/test/soundcloud", post(test_soundcloud))
        .route("/test/proxy/ws", get(test_proxy_ws))
}

#[cfg(test)]
mod tests {
    use utoipa::OpenApi;

    use super::ApiDoc;

    #[test]
    fn openapi_documents_stream_probe_and_drm_response() {
        let doc = serde_json::to_value(ApiDoc::openapi()).expect("openapi json");
        let paths = doc["paths"].as_object().expect("openapi paths");

        let stream_responses = paths["/api/stream/{id}"]["get"]["responses"]
            .as_object()
            .expect("stream responses");
        assert!(
            stream_responses.contains_key("422"),
            "stream endpoint must document 422 DRM response"
        );

        let probe_responses = paths["/api/stream/{id}/probe"]["get"]["responses"]
            .as_object()
            .expect("probe responses");
        assert!(probe_responses.contains_key("204"));
        assert!(probe_responses.contains_key("422"));
    }
}
