use url::Url;

use crate::{
    api::types::{ApiStatus, DownloadStartResponse},
    devices::DeviceService,
    downloader::{DownloadError, service::DownloadService, types::ServerEvent},
};

const PLAYER_SYNC_OPERATION: &str = "send-to-player";

impl DownloadService {
    pub(super) fn device_service(&self) -> DeviceService {
        DeviceService::new(
            self.library.clone(),
            self.settings.clone(),
            self.queue.events().clone(),
        )
    }

    pub(crate) async fn download_url_contents(&self, url: &Url) -> Result<(), DownloadError> {
        let all_tracks = self.worker.discover_tracks(url).await?;
        let to_download = self.filter_pending_tracks(all_tracks).await;

        if !to_download.is_empty() {
            for track in &to_download {
                self.queue.add_task(track.clone());
            }
            self.download_batch(to_download).await;
        } else {
            tracing::info!("Everything synced!");
        }

        Ok(())
    }

    pub async fn enqueue_to_player(
        &self,
        url: Url,
    ) -> Result<DownloadStartResponse, DownloadError> {
        self.device_service()
            .ensure_configured_player_connected()
            .await?;

        self.reserve_and_spawn(&url, |service, target_url| async move {
            if let Err(e) = service.download_url_contents(&target_url).await {
                service.queue.publish(ServerEvent::Error {
                    message: format!("Download failed: {e}"),
                });
                return;
            }
            match service.device_service().sync_connected_players().await {
                Ok(devices) => {
                    let message = format!("Sent to player(s): {}", devices.join(", "));
                    tracing::info!("{message}");
                    service.queue.publish(ServerEvent::operation(
                        PLAYER_SYNC_OPERATION,
                        "Sending to player",
                        &message,
                        1,
                        Some(1),
                        true,
                        None,
                    ));
                }
                Err(e) => {
                    let message = format!("Failed to send to player: {e}");
                    service.queue.publish(ServerEvent::Error {
                        message: message.clone(),
                    });
                    service.queue.publish(ServerEvent::operation(
                        PLAYER_SYNC_OPERATION,
                        "Sending to player",
                        &message,
                        0,
                        None,
                        true,
                        Some(message.clone()),
                    ));
                }
            }
        })?;

        Ok(DownloadStartResponse {
            status: ApiStatus::Queued,
            message: format!("Queued for player: {url}"),
        })
    }
}
