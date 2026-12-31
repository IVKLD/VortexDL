use std::sync::Arc;

use crate::settings::{SettingsManager, UserSettings};

pub type ProxyUrlFn = Arc<dyn Fn() -> Option<String> + Send + Sync>;

pub struct ClientProxyConfig<'a> {
    proxy_url: Option<&'a str>,
    settings_manager: Option<SettingsManager>,
}

impl<'a> ClientProxyConfig<'a> {
    pub fn new() -> Self {
        Self {
            proxy_url: None,
            settings_manager: None,
        }
    }

    pub fn with_proxy(mut self, proxy_url: Option<&'a str>) -> Self {
        self.proxy_url = proxy_url;
        self
    }

    pub fn with_settings_manager(mut self, settings_manager: SettingsManager) -> Self {
        self.settings_manager = Some(settings_manager);
        self
    }

    pub fn apply<B>(
        &self,
        settings: &UserSettings,
        mut builder: B,
        with_proxy: impl Fn(B, String) -> B,
        with_proxy_provider: impl Fn(B, ProxyUrlFn) -> B,
    ) -> B {
        if let Some(proxy) = self.proxy_url.or_else(|| settings.network.get_proxy_url()) {
            builder = with_proxy(builder, proxy.to_string());
        }
        if let Some(manager) = self.settings_manager.clone() {
            let provider: ProxyUrlFn = Arc::new(move || manager.get_proxy_url_sync());
            builder = with_proxy_provider(builder, provider);
        }
        builder
    }
}

impl Default for ClientProxyConfig<'_> {
    fn default() -> Self {
        Self::new()
    }
}
