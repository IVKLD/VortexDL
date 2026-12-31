use std::time::Duration;

use soundcloud_rs::{Client, Stream, StreamSource, StreamType, Track};
use tokio::task::JoinHandle;
use url::Url;

use crate::{
    infra::net,
    providers::{
        ProviderError,
        soundcloud::{
            ClientBuilder, SoundCloudProvider,
            transcoding::{
                RawTrack, RawTranscoding, cached_track_has_playable_protocol,
                select_transcoding_candidates,
            },
        },
    },
    settings::UserSettings,
};

impl SoundCloudProvider {
    pub async fn resolve_stream(
        &self,
        cached_track: Option<&Track>,
        id: i64,
    ) -> Result<StreamSource, ProviderError> {
        let client = self.client();
        let direct = resolve_client_stream(&client, cached_track, id).await;

        match direct {
            Ok((url, stream_type)) => Ok(StreamSource {
                url,
                stream_type,
                proxy_url: client.current_proxy_url().await,
            }),
            Err(err) if is_terminal_stream_error(&err) => Err(err),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                match race_stream(&settings, direct_err, id).await? {
                    ProxyRaceResult::Resolved {
                        url,
                        stream_type,
                        proxy_url,
                    } => Ok(StreamSource {
                        url,
                        stream_type,
                        proxy_url: Some(proxy_url),
                    }),
                    ProxyRaceResult::Terminal(err) => Err(err),
                }
            }
        }
    }

    pub async fn invalidate_hls_cache(&self) -> Result<(), ProviderError> {
        let old_client = self.client();
        let active_client_id = old_client.get_client_id_value().await;
        let proxy = old_client.current_proxy_url().await;
        let mut settings = self.settings.read().await.clone();
        settings.soundcloud.cached_client_id = Some(active_client_id);

        let mut builder =
            ClientBuilder::new(&settings).with_settings_manager(self.settings.clone());
        if let Some(proxy) = proxy.as_deref() {
            builder = builder.with_proxy(Some(proxy));
        }
        let client = builder.build().await?;
        self.replace_client(client);
        Ok(())
    }

    pub fn spawn_artwork_fetch(
        &self,
        artwork_url: Option<&Url>,
    ) -> Option<JoinHandle<Option<Vec<u8>>>> {
        let url = artwork_url?.clone();
        let settings = self.settings.clone();
        let http_clients = self.http_clients.clone();
        Some(tokio::spawn(async move {
            let proxy_url = settings
                .read()
                .await
                .network
                .get_proxy_url()
                .map(String::from);
            let client = match http_clients.get_or_create(proxy_url) {
                Ok(client) => client,
                Err(err) => {
                    tracing::warn!("Artwork fetch skipped: {err}");
                    return None;
                }
            };
            let resp = client
                .get(url)
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .ok()?;
            resp.bytes().await.ok().map(|b| b.to_vec())
        }))
    }
}

fn is_terminal_stream_error(err: &ProviderError) -> bool {
    matches!(
        err,
        ProviderError::DrmProtected
            | ProviderError::UnsupportedStream(_)
            | ProviderError::UnsupportedHlsEncryption(_)
    )
}

async fn resolve_client_stream(
    client: &Client,
    cached_track: Option<&Track>,
    id: i64,
) -> Result<(String, StreamType), ProviderError> {
    let raw_track = match cached_track {
        Some(track) if cached_track_has_playable_protocol(track) => RawTrack::from(track),
        _ => client.get::<RawTrack>(&format!("tracks/{id}")).await?,
    };

    let candidates = select_transcoding_candidates(&raw_track)?;
    let mut last_err = None;

    for candidate in candidates {
        match resolve_transcoding_url(client, candidate.transcoding).await {
            Ok(url) => return Ok((url, candidate.kind.stream_type())),
            Err(err) => last_err = Some(err),
        }
    }

    Err(last_err.unwrap_or_else(|| soundcloud_rs::Error::NoPlayableStream.into()))
}

async fn resolve_transcoding_url(
    client: &Client,
    transcoding: &RawTranscoding,
) -> Result<String, ProviderError> {
    let path = transcoding
        .url
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .ok_or(soundcloud_rs::Error::MissingTranscodingUrl)?;

    // `transcoding.url` is already an absolute SoundCloud API URL, so it must
    // be passed as `get_json`'s base_url (not as a path relative to the API root).
    let mut refreshed_client_id = false;
    let stream = loop {
        match client.get_json::<Stream, _>(path, None, None::<&()>).await {
            Ok((stream, _)) => break stream,
            Err(err) if err.is_status(401) && !refreshed_client_id => {
                refreshed_client_id = true;
                client.refresh_client_id().await?;
            }
            Err(err) => return Err(err.into()),
        }
    };

    stream
        .url
        .filter(|url| !url.trim().is_empty())
        .ok_or_else(|| soundcloud_rs::Error::MissingStreamUrl.into())
}

enum ProxyRaceResult {
    Resolved {
        url: String,
        stream_type: StreamType,
        proxy_url: String,
    },
    Terminal(ProviderError),
}

async fn race_stream(
    settings: &UserSettings,
    direct_err: ProviderError,
    id: i64,
) -> Result<ProxyRaceResult, ProviderError> {
    net::race_fallback_clients(
        settings,
        direct_err,
        |settings, proxy| async move {
            ClientBuilder::new(&settings)
                .with_proxy(Some(&proxy))
                .build()
                .await
        },
        move |client, proxy| async move {
            match resolve_client_stream(&client, None, id).await {
                Ok((url, stream_type)) => Ok(ProxyRaceResult::Resolved {
                    url,
                    stream_type,
                    proxy_url: proxy,
                }),
                // Deterministic errors are returned as an `Ok` outcome so
                // `race_proxies` stops the race immediately instead of
                // discarding the error as another failed proxy attempt.
                Err(err) if is_terminal_stream_error(&err) => Ok(ProxyRaceResult::Terminal(err)),
                Err(err) => Err(err),
            }
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::is_terminal_stream_error;
    use crate::providers::ProviderError;

    #[test]
    fn deterministic_stream_errors_are_terminal() {
        assert!(is_terminal_stream_error(&ProviderError::DrmProtected));
        assert!(is_terminal_stream_error(&ProviderError::UnsupportedStream(
            "dash".to_string()
        )));
        assert!(is_terminal_stream_error(
            &ProviderError::UnsupportedHlsEncryption("AES-128".to_string())
        ));
        assert!(!is_terminal_stream_error(&ProviderError::SoundCloud(
            soundcloud_rs::Error::NoPlayableStream
        )));
    }
}
