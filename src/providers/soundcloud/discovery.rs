use soundcloud_rs::Client;
use url::Url;

use crate::{
    domain::DiscoveredTrack,
    infra::net,
    providers::{
        ProviderError,
        soundcloud::{SoundCloudProvider, client::ClientBuilder},
    },
};

impl SoundCloudProvider {
    pub async fn discover(&self, url: &Url) -> Result<Vec<DiscoveredTrack>, ProviderError> {
        tracing::info!("Resolving SoundCloud URL: {url}");

        let client = self.client();
        match self.discover_with_client(url, &client).await {
            Ok(tracks) => Ok(tracks),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                let provider = self.clone();
                let target_url = url.clone();
                net::race_fallback_clients(
                    &settings,
                    direct_err,
                    |settings, proxy| async move {
                        ClientBuilder::new(&settings)
                            .with_proxy(Some(&proxy))
                            .build()
                            .await
                    },
                    move |client, _proxy| {
                        let provider = provider.clone();
                        let url = target_url.clone();
                        async move { provider.discover_with_client(&url, &client).await }
                    },
                )
                .await
            }
        }
    }

    async fn discover_with_client(
        &self,
        url: &Url,
        client: &Client,
    ) -> Result<Vec<DiscoveredTrack>, ProviderError> {
        let tracks = client.resolve_to_tracks(url.as_str()).await?;
        Ok(tracks
            .into_iter()
            .filter_map(DiscoveredTrack::from_track)
            .collect())
    }
}
