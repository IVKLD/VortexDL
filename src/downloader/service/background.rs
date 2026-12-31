use std::{future::Future, sync::Arc};

use url::Url;

use crate::downloader::{
    DownloadError, queue::DownloadQueue, service::DownloadService, types::ServerEvent,
};

pub(super) struct ReservedUrlGuard {
    queue: Arc<DownloadQueue>,
    url: Url,
}

impl Drop for ReservedUrlGuard {
    fn drop(&mut self) {
        self.queue.release_url(&self.url);
        self.queue.publish(ServerEvent::SyncFinished {
            url: Some(self.url.to_string()),
        });
    }
}

impl DownloadService {
    pub(super) fn reserve_and_spawn<F, Fut>(&self, url: &Url, job: F) -> Result<(), DownloadError>
    where
        F: FnOnce(Self, Url) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        if !self.queue.reserve_url(url) {
            return Err(DownloadError::AlreadyProcessing);
        }
        self.queue.publish(ServerEvent::SyncStarted {
            url: url.to_string(),
        });

        let service = self.clone();
        let target_url = url.clone();
        tokio::spawn(async move {
            let _guard = ReservedUrlGuard {
                queue: service.queue.clone(),
                url: target_url.clone(),
            };
            job(service, target_url).await;
        });
        Ok(())
    }
}
