use url::Url;

use crate::{
    api::types::DownloadStartResponse,
    downloader::{
        DownloadError,
        service::DownloadService,
        types::{OperationKind, ServerEvent},
    },
};

const PLAYER_SYNC_OPERATION: &str = "send-to-player";

impl DownloadService {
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
        self.device_service
            .ensure_configured_player_connected()
            .await?;

        self.spawn_download_job(&url, |service, target_url| async move {
            service.download_url_contents(&target_url).await?;
            match service.device_service.sync_connected_players().await {
                Ok(devices) => {
                    let message = format!("Sent to player(s): {}", devices.join(", "));
                    tracing::info!("{message}");
                    service.queue.publish(ServerEvent::operation_finished(
                        OperationKind::SendToPlayer,
                        PLAYER_SYNC_OPERATION,
                        "Sending to player",
                        &message,
                        1,
                        Some(1),
                    ));
                }
                Err(e) => {
                    let message = format!("Failed to send to player: {e}");
                    service.queue.publish(ServerEvent::Error {
                        message: message.clone(),
                    });
                    service.queue.publish(ServerEvent::operation_failed(
                        OperationKind::SendToPlayer,
                        PLAYER_SYNC_OPERATION,
                        "Sending to player",
                        message,
                    ));
                }
            }
            Ok(())
        })?;

        Ok(Self::queued_response(&url, "Queued for player: "))
    }
}
