use std::future::Future;

use super::race_proxies;
use crate::{providers::ProviderError, settings::UserSettings};

/// Runs an operation concurrently across configured fallback proxies, building
/// a provider-specific client for each proxy. Returns the direct error when
/// proxy fallback is disabled or has no configured proxies.
pub async fn race_fallback_clients<T, C, BuildFut, B, OpFut, F>(
    settings: &UserSettings,
    direct_err: ProviderError,
    build_client: B,
    op: F,
) -> Result<T, ProviderError>
where
    T: Send + 'static,
    C: Send + 'static,
    BuildFut: Future<Output = Result<C, ProviderError>> + Send + 'static,
    B: Fn(UserSettings, String) -> BuildFut + Clone + Send + Sync + 'static,
    OpFut: Future<Output = Result<T, ProviderError>> + Send + 'static,
    F: Fn(C, String) -> OpFut + Clone + Send + Sync + 'static,
{
    if !settings.network.use_proxy || settings.network.fallback_proxies.is_empty() {
        return Err(direct_err);
    }

    let settings_clone = settings.clone();
    race_proxies(
        &settings.network.fallback_proxies,
        settings.network.max_concurrent_proxies,
        move |proxy| {
            let settings = settings_clone.clone();
            let build_client = build_client.clone();
            let op = op.clone();
            async move {
                let client = build_client(settings, proxy.clone()).await?;
                op(client, proxy).await
            }
        },
    )
    .await
}
