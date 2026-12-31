use yt_audio_downloader::VideoMetadata;

use crate::{
    infra::net,
    providers::{
        ProviderError,
        youtube::{ClientBuilder, YouTubeProvider},
    },
};

impl YouTubeProvider {
    pub async fn fetch_metadata(&self, target: &str) -> Result<VideoMetadata, ProviderError> {
        match self.client.fetch_metadata(target).await {
            Ok(metadata) => Ok(metadata),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                let target = target.to_string();
                net::race_fallback_clients(
                    &settings,
                    ProviderError::from(direct_err),
                    |settings, proxy| async move {
                        ClientBuilder::new(&settings)
                            .with_proxy(Some(&proxy))
                            .build()
                            .await
                    },
                    move |client, _proxy| {
                        let target = target.clone();
                        async move {
                            let metadata = client.fetch_metadata(&target).await?;
                            Ok(metadata)
                        }
                    },
                )
                .await
            }
        }
    }

    pub async fn search_page(
        &self,
        query: &str,
        continuation: Option<&str>,
    ) -> Result<(Vec<VideoMetadata>, Option<String>), ProviderError> {
        match self.client.search_page(query, continuation).await {
            Ok(page) => Ok(page),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                let query = query.to_string();
                let continuation = continuation.map(str::to_string);
                net::race_fallback_clients(
                    &settings,
                    ProviderError::from(direct_err),
                    |settings, proxy| async move {
                        ClientBuilder::new(&settings)
                            .with_proxy(Some(&proxy))
                            .build()
                            .await
                    },
                    move |client, _proxy| {
                        let query = query.clone();
                        let continuation = continuation.clone();
                        async move {
                            let page = client.search_page(&query, continuation.as_deref()).await?;
                            Ok(page)
                        }
                    },
                )
                .await
            }
        }
    }
}
