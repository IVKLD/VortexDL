use soundcloud_rs::Client;

use crate::{
    infra::net,
    providers::{
        ProviderError,
        soundcloud::{ClientBuilder, SoundCloudProvider},
    },
};

impl SoundCloudProvider {
    pub async fn track_waveform(&self, id: i64) -> Result<Vec<f32>, ProviderError> {
        let client = self.client();
        match fetch_waveform(&client, id).await {
            Ok(samples) => Ok(samples),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                net::race_fallback_clients(
                    &settings,
                    direct_err,
                    |settings, proxy| async move {
                        ClientBuilder::new(&settings)
                            .with_proxy(Some(&proxy))
                            .build()
                            .await
                    },
                    move |client, _proxy| async move { fetch_waveform(&client, id).await },
                )
                .await
            }
        }
    }
}

async fn fetch_waveform(client: &Client, id: i64) -> Result<Vec<f32>, ProviderError> {
    let waveform = client.get_track_waveform(id).await?;
    Ok(normalize_waveform(
        waveform.samples.as_deref().unwrap_or_default(),
    ))
}

pub(super) fn normalize_waveform(samples: &[f64]) -> Vec<f32> {
    let max = samples.iter().copied().fold(0.0_f64, f64::max);
    if max <= 0.0 {
        return Vec::new();
    }

    samples
        .iter()
        .map(|sample| ((sample / max).clamp(0.0, 1.0)) as f32)
        .collect()
}
