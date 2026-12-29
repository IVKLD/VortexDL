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
        let direct = resolve_client_stream(&self.client, cached_track, id).await;

        match direct {
            Ok((url, stream_type)) => Ok(StreamSource {
                url,
                stream_type,
                proxy_url: self.client.current_proxy_url().await,
            }),
            Err(err) if is_terminal_stream_error(&err) => Err(err),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                if !settings.network.use_proxy || settings.network.fallback_proxies.is_empty() {
                    return Err(direct_err);
                }

                let (url, stream_type, proxy_url) = race_stream(&settings, id).await?;
                Ok(StreamSource {
                    url,
                    stream_type,
                    proxy_url,
                })
            }
        }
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
            let client = http_clients.get_or_create(proxy_url);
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
    id: i64,
) -> Result<(String, StreamType, Option<String>), ProviderError> {
    let settings_clone = settings.clone();
    let outcome = net::race_proxies(
        &settings.network.fallback_proxies,
        settings.network.max_concurrent_proxies,
        move |proxy| {
            let settings = settings_clone.clone();
            async move {
                let client = ClientBuilder::new(&settings)
                    .with_proxy(Some(&proxy))
                    .build()
                    .await?;
                match resolve_client_stream(&client, None, id).await {
                    Ok((url, stream_type)) => Ok(ProxyRaceResult::Resolved {
                        url,
                        stream_type,
                        proxy_url: proxy,
                    }),
                    // Deterministic errors are returned as an `Ok` outcome so
                    // `race_proxies` stops the race immediately instead of
                    // discarding the error as another failed proxy attempt.
                    Err(err) if is_terminal_stream_error(&err) => {
                        Ok(ProxyRaceResult::Terminal(err))
                    }
                    Err(err) => Err(err),
                }
            }
        },
    )
    .await?;

    match outcome {
        ProxyRaceResult::Resolved {
            url,
            stream_type,
            proxy_url,
        } => Ok((url, stream_type, Some(proxy_url))),
        ProxyRaceResult::Terminal(err) => Err(err),
    }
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
