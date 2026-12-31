use std::{future::Future, sync::Arc};

use tokio::sync::RwLock;

use super::auto_git::{auto_git_enabled, run_auto_git_sync};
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
        state.device_service.scan_all_players().await?;
        return Ok(());
    }

    if args.serve {
        background::start_library_watcher(
            state.library.clone(),
            state.settings.clone(),
            state.download_queue.clone(),
            state.events.clone(),
        )
        .await?;

        crate::devices::init_device_tracker(
            state.library.clone(),
            state.settings.clone(),
            state.events.clone(),
        );

        let auto_git = {
            let s = state.settings.read().await;
            auto_git_enabled(&s.library_sync)
        };
        if auto_git {
            let sync_service = state.library_sync_service.clone();
            let events = state.events.clone();
            tokio::spawn(async move {
                run_auto_git_sync(&sync_service, &events, "Startup", |conflicts| {
                    tracing::warn!(
                        "Startup git library sync has {conflicts} conflict(s); resolve them in settings"
                    );
                })
                .await;
            });
        }

        api::run_server(state, &args).await?;
        return Ok(());
    }

    if args.sync_player {
        state.device_service.sync_configured_players().await?;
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
    std::fs::create_dir_all(&output_dir)?;

    let library = Arc::new(RwLock::new(Library::default()));
    let settings_manager = SettingsManager::new(settings.clone());
    let library_service = LibraryService::new(library, settings_manager.clone());
    let soundcloud_client = with_spinner(
        "Initializing SoundCloud...",
        "SoundCloud ready",
        SoundCloudClientBuilder::new(&settings)
            .with_settings_manager(settings_manager.clone())
            .build(),
    )
    .await?;

    let youtube_client = with_spinner("Initializing YouTube...", "YouTube ready", async {
        if yt_audio_downloader::ensure_youtube_cookies_available()
            .await
            .is_none()
        {
            tracing::warn!(
                "YouTube cookies not found (auto-import from browsers failed). Playback/downloads may be restricted."
            );
        }
        YouTubeClientBuilder::new(&settings)
            .with_settings_manager(settings_manager.clone())
            .build()
            .await
    })
    .await?;

    let state = AppState::new(
        soundcloud_client,
        youtube_client,
        library_service,
        settings_manager,
    );

    let pb_idx = terminal::create_standalone_spinner("Indexing local library...");
    state.library.reindex().await?;
    state.library_sync_service.reconcile_local().await?;
    pb_idx.finish_with_message("Local library indexed");

    Ok(state)
}

async fn with_spinner<T, E>(
    start: &str,
    done: &'static str,
    future: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    let pb = terminal::create_standalone_spinner(start);
    let result = future.await;
    if result.is_ok() {
        pb.finish_with_message(done);
    }
    result
}
