use std::sync::Arc;

use tokio::sync::RwLock;

use crate::{
    api,
    app::{AppError, background, state::AppState},
    cli::{self, Args},
    infra,
    library::{Library, LibraryService},
    providers::{
        soundcloud::ClientBuilder as SoundCloudClientBuilder,
        youtube::ClientBuilder as YouTubeClientBuilder,
    },
    settings::SettingsManager,
    terminal,
};

pub async fn run(args: Args) -> Result<(), AppError> {
    let state = init_app(&args).await?;

    if args.scan_player {
        state.device_service().scan_all_players().await?;
        return Ok(());
    }

    if args.serve {
        background::start_library_watcher(
            state.library.clone(),
            state.device_service(),
            state.settings.clone(),
            state.download_queue.clone(),
            state.events.clone(),
        )
        .await?;

        state.device_service().init_tracker();

        let auto_git = {
            let s = state.settings.read().await;
            s.library_sync.enabled && s.library_sync.auto_sync
        };
        if auto_git {
            let sync_service = state.library_sync_service();
            tokio::spawn(async move {
                match sync_service
                    .apply_git(&crate::library::sync::SyncApplyRequest::default())
                    .await
                {
                    Ok(outcome) if outcome.status == "conflicts" => {
                        tracing::warn!(
                            "Startup git library sync has {} conflict(s)",
                            outcome.conflicts.len()
                        );
                    }
                    Ok(outcome) => tracing::info!("Startup git library sync: {}", outcome.message),
                    Err(e) => tracing::warn!("Startup git library sync failed: {e}"),
                }
            });
        }

        api::run_server(state, &args).await?;
        return Ok(());
    }

    if args.sync_player {
        state.device_service().sync_configured_players().await?;
        return Ok(());
    }

    if let Some(ref url) = args.url {
        cli::run_download(&state, url, &args.proxies).await?;
        return Ok(());
    }

    Ok(())
}

pub async fn init_app(args: &Args) -> Result<AppState, AppError> {
    infra::db::init()?;
    let mut settings = infra::db::SettingsRepo::get()?;
    let output_dir = args.resolve_output_dir(&settings);
    settings.downloads.output_path = output_dir.to_string_lossy().to_string();
    infra::FileService::ensure_dir_sync(&output_dir)?;

    let pb_sc = terminal::create_standalone_spinner("Initializing SoundCloud...");
    let library = Arc::new(RwLock::new(Library::default()));
    let settings_manager = SettingsManager::new(settings.clone());
    let library_service = LibraryService::new(library, settings_manager.clone());
    let soundcloud_client = SoundCloudClientBuilder::new(&settings)
        .with_settings_manager(settings_manager.clone())
        .build()
        .await?;
    pb_sc.finish_with_message("SoundCloud ready");

    let pb_yt = terminal::create_standalone_spinner("Initializing YouTube...");
    if yt_audio_downloader::ensure_youtube_cookies_available()
        .await
        .is_none()
    {
        tracing::warn!(
            "YouTube cookies not found (auto-import from browsers failed). Playback/downloads may be restricted."
        );
    }
    let youtube_client = YouTubeClientBuilder::new(&settings)
        .with_settings_manager(settings_manager.clone())
        .build()
        .await?;
    pb_yt.finish_with_message("YouTube ready");

    let state = AppState::new(
        soundcloud_client,
        youtube_client,
        library_service,
        settings_manager,
    );

    let pb_idx = terminal::create_standalone_spinner("Indexing local library...");
    state.library_service().reindex().await;
    if let Err(e) = state.library_sync_service().reconcile_local().await {
        tracing::warn!("Initial library sync state reconciliation failed: {e}");
    }
    pb_idx.finish_with_message("Local library indexed");

    Ok(state)
}
