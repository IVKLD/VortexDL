use soundcloud_rs::{Client, ClientBuilder as RawClientBuilder, ProxyUrlProvider};

use crate::{
    providers::{ProviderError, proxy_config::ClientProxyConfig},
    settings::{SettingsManager, UserSettings},
};

pub struct ClientBuilder<'a> {
    settings: &'a UserSettings,
    proxy: ClientProxyConfig<'a>,
}

impl<'a> ClientBuilder<'a> {
    pub fn new(settings: &'a UserSettings) -> Self {
        Self {
            settings,
            proxy: ClientProxyConfig::new(),
        }
    }

    pub fn with_proxy(mut self, proxy_url: Option<&'a str>) -> Self {
        self.proxy = self.proxy.with_proxy(proxy_url);
        self
    }

    pub fn with_settings_manager(mut self, settings_manager: SettingsManager) -> Self {
        self.proxy = self.proxy.with_settings_manager(settings_manager);
        self
    }

    pub async fn build(self) -> Result<Client, ProviderError> {
        let mut builder = RawClientBuilder::new()
            .with_max_retries(self.settings.system.max_retries)
            .with_retry_on_401(true);

        if let Some(cached_id) = &self.settings.soundcloud.cached_client_id {
            builder = builder.with_client_id(cached_id.clone());
        }

        let builder = self.proxy.apply(
            self.settings,
            builder,
            |builder, proxy| builder.with_proxy(proxy),
            |builder, provider| builder.with_proxy_provider(ProxyUrlProvider(provider)),
        );

        Ok(builder.build().await?)
    }
}
