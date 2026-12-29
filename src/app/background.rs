use std::{fs, path::Path, sync::Arc, time::Duration};

use notify::{
    Config as WatcherConfig, Event, RecommendedWatcher, RecursiveMode, Result as NotifyResult,
    Watcher,
};
use tokio::sync::mpsc;

use crate::{
    app::AppError,
    devices::{DeviceService, is_pulling},
    domain::AudioFormat,
    downloader::{DownloadQueue, MessageLevel, OperationProgress, ServerEvent},
    infra::EventBus,
    library::{
        LibraryService,
        sync::{LibrarySyncService, SyncApplyRequest},
    },
    settings::SettingsManager,
};

/// Sets up a filesystem watcher using inotify/system events to monitor the music downloads folder.
/// Debounces incoming file events so that completed downloads/copies trigger a single clean re-scan,
/// and dynamically rebinds if output_path changes in settings.
pub async fn start_library_watcher(
    library: LibraryService,
    devices: DeviceService,
    settings: SettingsManager,
    queue: Arc<DownloadQueue>,
    events: EventBus,
) -> Result<(), AppError> {
    let (tx, mut rx) = mpsc::unbounded_channel();

    let mut watcher = RecommendedWatcher::new(
        move |res: NotifyResult<Event>| {
            if let Ok(event) = res {
                let _ = tx.send(event);
            }
        },
        WatcherConfig::default(),
    )?;

    let path_to_watch = settings.read().await.downloads.output_path.clone();

    watcher.watch(Path::new(&path_to_watch), RecursiveMode::Recursive)?;
    tracing::info!("Library watcher monitoring directory: {}", path_to_watch);

    tokio::spawn(async move {
        let mut watcher = watcher;
        let mut path_to_watch = path_to_watch;
        let debounce_duration = Duration::from_secs(2);
        let mut debounce_timer = std::pin::pin!(tokio::time::sleep(debounce_duration));
        let mut has_pending_events = false;
        let mut settings_rx = settings.subscribe_changes();

        loop {
            tokio::select! {
                Some(event) = rx.recv() => {
                    if is_relevant(&event) {
                        debounce_timer.as_mut().reset(tokio::time::Instant::now() + debounce_duration);
                        has_pending_events = true;
                    }
                }
                Ok(()) = settings_rx.changed() => {
                    let current_base_path = settings.read().await.downloads.output_path.clone();

                    if current_base_path != path_to_watch {
                        tracing::info!("Library watcher: base path changed from {} to {}", path_to_watch, current_base_path);
                        if let Err(e) = watcher.unwatch(Path::new(&path_to_watch)) {
                            tracing::warn!("Library watcher: failed to unwatch {}: {e}", path_to_watch);
                        }
                        let _ = fs::create_dir_all(&current_base_path);
                        match watcher.watch(Path::new(&current_base_path), RecursiveMode::Recursive) {
                            Ok(()) => {
                                path_to_watch = current_base_path;
                                tracing::info!("Library watcher: now monitoring directory: {}", path_to_watch);
                                debounce_timer.as_mut().reset(tokio::time::Instant::now() + debounce_duration);
                                has_pending_events = true;
                            }
                            Err(e) => {
                                tracing::error!("Library watcher: failed to watch new directory {}: {e}", current_base_path);
                            }
                        }
                    }
                }
                () = &mut debounce_timer, if has_pending_events => {
                    if !queue.is_idle() {
                        tracing::debug!("Library watcher: filesystem changes detected, but downloads are active. Deferring sync.");
                        debounce_timer.as_mut().reset(tokio::time::Instant::now() + debounce_duration);
                        continue;
                    }

                    has_pending_events = false;

                    tracing::info!("Library watcher: changes detected, reindexing library");

                    events.publish(ServerEvent::Message {
                        message: "Library changes detected, reindexing...".to_string(),
                        level: MessageLevel::Info,
                    });
                    events.publish(ServerEvent::OperationProgress {
                        operation: OperationProgress {
                            id: "library-reindex".to_string(),
                            label: "Reindexing library".to_string(),
                            phase: "Scanning music directory...".to_string(),
                            current: 0,
                            total: None,
                            done: false,
                            error: None,
                        },
                    });

                    let count = library.reindex().await;
                    events.publish(ServerEvent::OperationProgress {
                        operation: OperationProgress {
                            id: "library-reindex".to_string(),
                            label: "Reindexing library".to_string(),
                            phase: format!("Indexed {count} tracks"),
                            current: count as u64,
                            total: Some(count as u64),
                            done: true,
                            error: None,
                        },
                    });

                    let sync_service =
                        LibrarySyncService::new(library.clone(), settings.clone(), events.clone());
                    let sync_summary = match sync_service.reconcile_local().await {
                        Ok(s) => s,
                        Err(e) => {
                            tracing::error!("Library sync reconcile failed: {e}");
                            Default::default()
                        }
                    };
                    let sync_settings = settings.read().await.library_sync.clone();
                    if sync_settings.enabled
                        && sync_settings.auto_sync
                        && sync_summary.changed() > 0
                    {
                        match sync_service.apply_git(&SyncApplyRequest::default()).await {
                            Ok(outcome) if outcome.status == "conflicts" => {
                                events.publish(ServerEvent::Message {
                                    message: format!(
                                        "Library git sync has {} conflict(s); resolve them in settings",
                                        outcome.conflicts.len()
                                    ),
                                    level: MessageLevel::Error,
                                });
                            }
                            Ok(outcome) => {
                                tracing::info!("Auto git library sync: {}", outcome.message);
                            }
                            Err(e) => {
                                tracing::warn!("Auto git library sync failed: {e}");
                            }
                        }
                    }

                    if !is_pulling() {
                        devices.sync_connected().await;
                    } else {
                        tracing::debug!("Library watcher: pull from device in progress, skipping reverse sync");
                    }

                    events.publish(ServerEvent::Message {
                        message: "Library reindexing and sync completed".to_string(),
                        level: MessageLevel::Info,
                    });
                    events.publish(ServerEvent::SyncFinished { url: None });
                }
            }
        }
    });

    Ok(())
}

fn is_relevant(event: &Event) -> bool {
    let is_mutation = event.kind.is_create() || event.kind.is_modify() || event.kind.is_remove();
    if !is_mutation {
        return false;
    }

    event.paths.iter().any(|path| {
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| name.starts_with('.'))
        {
            return false;
        }

        AudioFormat::from_path(path) != AudioFormat::Unknown
    })
}
