use yt_audio_downloader::AudioStreamResponse;

use crate::{
    infra::net,
    providers::{
        ProviderError,
        youtube::{YouTubeProvider, client::ClientBuilder},
    },
};

impl YouTubeProvider {
    pub async fn resolve_stream(
        &self,
        target: &str,
    ) -> Result<(AudioStreamResponse, Option<String>), ProviderError> {
        match self.client.resolve_stream(target).await {
            Ok(info) => Ok((info, self.client.current_proxy_url().await)),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                let target = target.to_string();
                let (info, used_proxy) = net::race_fallback_clients(
                    &settings,
                    ProviderError::from(direct_err),
                    |settings, proxy| async move {
                        ClientBuilder::new(&settings)
                            .with_proxy(Some(&proxy))
                            .build()
                            .await
                    },
                    move |client, proxy| {
                        let target = target.clone();
                        async move {
                            let stream_info = client.resolve_stream(&target).await?;
                            Ok((stream_info, proxy))
                        }
                    },
                )
                .await?;

                Ok((info, Some(used_proxy)))
            }
        }
    }
}
