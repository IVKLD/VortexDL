use std::path::{Path, PathBuf};

use tokio::sync::watch;
use url::Url;

use crate::{
    domain::{AudioFormat, DiscoveredTrack, SourcePlatform},
    downloader::{cancellation, error::DownloadError, types::DownloadTask},
    infra::{FileService, verify_audio_file},
    providers::{ProgressCallback, ProviderError, SoundCloudProvider, YouTubeProvider},
};

pub struct DownloadedTrackInfo {
    pub file_path: PathBuf,
    pub size: u64,
    pub format: AudioFormat,
}

#[derive(Clone)]
pub struct TrackDownloader {
    pub soundcloud: SoundCloudProvider,
    pub youtube: YouTubeProvider,
}

impl TrackDownloader {
    pub fn new(soundcloud: SoundCloudProvider, youtube: YouTubeProvider) -> Self {
        Self {
            soundcloud,
            youtube,
        }
    }

    pub async fn download(
        &self,
        task: &mut DownloadTask,
        cancel_rx: Option<watch::Receiver<bool>>,
        on_progress: Option<ProgressCallback>,
    ) -> Result<Option<DownloadedTrackInfo>, DownloadError> {
        let part_path = part_path(&task.file_path);
        let result = {
            let part_path = part_path.clone();
            let download_future = self.execute_download(task, &part_path, on_progress);
            cancellation::run_with_cancellation(cancel_rx, download_future).await
        };

        match result {
            Some(Ok(())) => finalize_download(task, &part_path).await,
            Some(Err(err)) => {
                let _ = FileService::remove_file_if_exists(&part_path).await;
                Err(err)
            }
            None => {
                let _ = FileService::remove_file_if_exists(&part_path).await;
                Ok(None)
            }
        }
    }

    async fn execute_download(
        &self,
        task: &mut DownloadTask,
        output_path: &Path,
        on_progress: Option<ProgressCallback>,
    ) -> Result<(), DownloadError> {
        match task.platform {
            SourcePlatform::YouTube => {
                let url_or_id = task
                    .track
                    .permalink_url
                    .as_ref()
                    .map(|u| u.as_str())
                    .unwrap_or("");
                self.youtube
                    .download(output_path, url_or_id, on_progress)
                    .await?;
                Ok(())
            }
            SourcePlatform::SoundCloud => {
                self.soundcloud
                    .download(task.track.id, output_path, on_progress)
                    .await?;
                Ok(())
            }
            SourcePlatform::Local => Err(DownloadError::LocalTrack {
                name: task.display_name(),
                id: task.track.id,
            }),
        }
    }

    pub async fn discover_tracks(&self, url: &Url) -> Result<Vec<DiscoveredTrack>, DownloadError> {
        let platform = SourcePlatform::detect_from_url_str(url.as_str());
        let tracks = match platform {
            SourcePlatform::YouTube => self.youtube.discover(url).await?,
            SourcePlatform::SoundCloud => self.soundcloud.discover(url).await?,
            SourcePlatform::Local => {
                return Err(ProviderError::UnsupportedPlatform(url.to_string()).into());
            }
        };
        Ok(tracks)
    }

    pub fn spawn_artwork_fetch(
        &self,
        task: &DownloadTask,
    ) -> Option<tokio::task::JoinHandle<Option<Vec<u8>>>> {
        match task.platform {
            SourcePlatform::SoundCloud => self
                .soundcloud
                .spawn_artwork_fetch(task.track.artwork_url.as_ref()),
            SourcePlatform::YouTube | SourcePlatform::Local => None,
        }
    }
}

fn part_path(file_path: &Path) -> PathBuf {
    let mut part = file_path.as_os_str().to_os_string();
    part.push(".part");
    PathBuf::from(part)
}

async fn finalize_download(
    task: &DownloadTask,
    part_path: &Path,
) -> Result<Option<DownloadedTrackInfo>, DownloadError> {
    if let Err(err) = verify_audio_file(part_path).await {
        let _ = FileService::remove_file_if_exists(part_path).await;
        return Err(ProviderError::from(err).into());
    }

    let size = tokio::fs::metadata(part_path)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    if let Err(err) = tokio::fs::rename(part_path, &task.file_path).await {
        let _ = FileService::remove_file_if_exists(part_path).await;
        return Err(DownloadError::Io(err));
    }

    let format = AudioFormat::from_path(&task.file_path);
    Ok(Some(DownloadedTrackInfo {
        file_path: task.file_path.clone(),
        size,
        format,
    }))
}
