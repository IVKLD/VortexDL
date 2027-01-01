pub mod errors;
pub mod handlers;
mod openapi;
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
        list::{get_device_storage_info, list_adb_devices},
        scan::scan_adb_device,
        sync::{
            apply_device_library_sync, plan_device_library_sync, pull_adb_device, sync_adb_device,
            sync_connected_devices,
        },
        ws::devices_ws,
    },
    download::{
        direct::direct_download,
        events::download_events,
        player::start_player_download,
        queue::{get_download_queue, get_syncing_urls, remove_from_queue, start_download},
    },
    library_sync::{
        apply_git_library_sync, generate_ssh_key, get_library_sync_status, get_ssh_key,
        plan_git_library_sync, test_git_connection, trust_ssh_host,
    },
    playlists::{resolve_playlist, resolve_playlist_by_id},
    search::{playlists::search_playlists, tracks::search_tracks},
    settings::{
        config::{get_settings, update_settings},
        diagnostics::{test_proxy_ws, test_soundcloud},
        sync::{get_snapshot_handler, sync_handler},
    },
    stream::{stream_audio, stream_probe, stream_waveform},
    tracks::{
        library::reindex_library,
        list::get_tracks,
        manage::remove_tracks,
        stats::{clear_deleted_stats, get_library_stats},
    },
};
use openapi::ApiDoc;
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{app::AppState, cli::Args};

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
        .route("/player", post(start_player_download))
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
    Router::new()
        .route("/resolve", get(resolve_playlist))
        .route("/by-id", get(resolve_playlist_by_id))
}

fn devices_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_adb_devices))
        .route("/sync", post(sync_connected_devices))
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
