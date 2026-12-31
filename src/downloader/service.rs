mod background;
mod player;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use futures::stream::{self, StreamExt};
use url::Url;

use crate::{
    api::types::DownloadStartResponse,
    devices::DeviceService,
    domain::DiscoveredTrack,
    downloader::{
        DownloadError,
        queue::DownloadQueue,
        track::{DownloadedTrackInfo, TrackDownloader},
        types::DownloadTask,
    },
    events::DownloadItem,
    infra::system_time_to_secs,
    library::{LibraryService, RegisterDownloadedTrackArgs},
    providers::ProgressCallback,
    settings::SettingsManager,
};

#[derive(Clone)]
pub struct DownloadService {
    library: LibraryService,
    worker: TrackDownloader,
    queue: Arc<DownloadQueue>,
    settings: SettingsManager,
    device_service: DeviceService,
}

impl DownloadService {
    pub fn new(
        library: LibraryService,
        worker: TrackDownloader,
        queue: Arc<DownloadQueue>,
        settings: SettingsManager,
        device_service: DeviceService,
    ) -> Self {
        Self {
            library,
            worker,
            queue,
            settings,
            device_service,
        }
    }

    pub fn snapshot(&self) -> Vec<DownloadItem> {
        self.queue.snapshot()
    }

    pub async fn enqueue(&self, url: Url) -> Result<DownloadStartResponse, DownloadError> {
        self.spawn_download_job(&url, |service, target_url| async move {
            service.download_url(&target_url).await
        })?;
        Ok(Self::queued_response(&url, "Started for: "))
    }
    pub async fn download_url(&self, url: &Url) -> Result<(), DownloadError> {
        self.download_url_contents(url).await?;
        self.finalize_sync().await?;
        Ok(())
    }

    async fn filter_pending_tracks(&self, tracks: Vec<DiscoveredTrack>) -> Vec<DiscoveredTrack> {
        let mut pending = Vec::with_capacity(tracks.len());
        for track in tracks {
            let exists = self.library.is_track_downloaded(track.id).await;
            if exists {
                tracing::info!(
                    "Skipping {} - {} (already downloaded)",
                    track.artist,
                    track.title
                );
            } else {
                pending.push(track);
            }
        }
        pending
    }

    async fn download_batch(&self, tracks: Vec<DiscoveredTrack>) {
        let total_tracks = tracks.len();

        let (max_concurrent, naming_template, output_dir) = {
            let s = self.settings.read().await;
            (
                (s.downloads.max_concurrent as usize).max(1),
                s.downloads.naming_template.clone(),
                PathBuf::from(&s.downloads.output_path),
            )
        };

        let results: Vec<bool> = stream::iter(tracks)
            .map(|track| {
                let service = self.clone();
                let naming_template = naming_template.clone();
                let output_dir = output_dir.clone();

                async move {
                    service
                        .process_track(track, &naming_template, &output_dir)
                        .await
                }
            })
            .buffer_unordered(max_concurrent)
            .collect()
            .await;

        let succeeded = results.iter().filter(|&&ok| ok).count();
        let failed = total_tracks.saturating_sub(succeeded);
        tracing::info!("Sync complete. {succeeded} downloaded, {failed} failed or canceled.");
    }

    async fn process_track(
        &self,
        track: DiscoveredTrack,
        naming_template: &str,
        output_dir: &Path,
    ) -> bool {
        let mut task = DownloadTask::new(&track, naming_template, output_dir);
        match self.execute_track(&mut task).await {
            Ok(completed) => completed,
            Err(err) => {
                self.record_failure(&task, &err);
                false
            }
        }
    }

    async fn execute_track(&self, task: &mut DownloadTask) -> Result<bool, DownloadError> {
        let cancel_rx = self.queue.get_cancel_receiver(task.track.id);
        self.queue.update_downloading(task.track.id);

        let queue = self.queue.clone();
        let track_id = task.track.id;
        let on_progress: ProgressCallback = Arc::new(move |pos, total| {
            queue.update_progress(track_id, pos, total);
        });

        let artwork_handle = self.worker.spawn_artwork_fetch(task);
        let Some(info) = self
            .worker
            .download(task, cancel_rx, Some(on_progress))
            .await?
        else {
            tracing::info!("Track download canceled: {}", task.display_name());
            if let Some(h) = artwork_handle {
                h.abort();
            }
            return Ok(false);
        };

        self.finalize_track(task, info, artwork_handle).await?;
        Ok(true)
    }

    async fn finalize_track(
        &self,
        task: &DownloadTask,
        info: DownloadedTrackInfo,
        artwork_handle: Option<tokio::task::JoinHandle<Option<Vec<u8>>>>,
    ) -> Result<(), DownloadError> {
        tracing::info!("[OK] {}", task.display_name());

        let artwork_data = match artwork_handle {
            Some(handle) => handle.await.unwrap_or_default(),
            None => None,
        };

        let permalink_url = task.track.permalink_url.clone();
        let track_id = task.track.id;
        let size = info.size;

        self.library
            .register_downloaded_track(RegisterDownloadedTrackArgs {
                id: track_id,
                path: task.file_path.clone(),
                title: task.track.title.clone(),
                artist: task.track.artist.clone(),
                artwork_url: task.track.artwork_url.clone(),
                source_url: permalink_url.clone(),
                platform: task.platform,
                artwork_data,
                size,
            })
            .await?;

        let now = system_time_to_secs(SystemTime::now());
        self.queue.update_finished(
            task.track.id,
            info.format,
            now,
            permalink_url.as_ref(),
            size,
        );
        Ok(())
    }

    fn record_failure(&self, task: &DownloadTask, err: &DownloadError) {
        let short_err = err.user_message();
        tracing::error!("Failed to download {}: {short_err}", task.display_name());
        self.queue.update_failed(task.track.id, &short_err);
    }

    async fn finalize_sync(&self) -> Result<(), DownloadError> {
        crate::devices::sync_connected(
            self.library.clone(),
            self.settings.clone(),
            self.queue.events().clone(),
        )
        .await;
        self.worker.soundcloud.sync_client_id().await?;
        Ok(())
    }
}
