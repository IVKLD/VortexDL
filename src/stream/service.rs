use std::time::Instant;

use axum::{
    body::Body,
    extract::Request,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use reqwest::{
    Client,
    header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE},
};
use soundcloud_rs::{StreamSource, StreamType};
use tower::ServiceExt;
use tower_http::services::ServeFile;
use yt_audio_downloader::AudioStreamResponse;

use crate::{
    domain::SourcePlatform,
    infra::net::HttpClientPool,
    library::LibraryService,
    providers::{ByteRange, HlsPlaylist, ProviderError, SoundCloudProvider, YouTubeProvider},
    search::cache::SearchCache,
    stream::{
        cache::{CachedStream, StreamCache, StreamTarget},
        error::StreamError,
        hls::HlsStreamer,
        types::WaveformResponse,
    },
};

#[derive(Clone)]
pub struct StreamService {
    library: LibraryService,
    cache: StreamCache,
    search_cache: SearchCache,
    http_clients: HttpClientPool,
    soundcloud: SoundCloudProvider,
    youtube: YouTubeProvider,
}

impl StreamService {
    pub fn new(
        library: LibraryService,
        cache: StreamCache,
        search_cache: SearchCache,
        http_clients: HttpClientPool,
        soundcloud: SoundCloudProvider,
        youtube: YouTubeProvider,
    ) -> Self {
        Self {
            library,
            cache,
            search_cache,
            http_clients,
            soundcloud,
            youtube,
        }
    }

    pub async fn serve(
        &self,
        id: i64,
        url_param: Option<String>,
        req: Request,
    ) -> Result<Response, StreamError> {
        if let Some(track) = self.library.get_track(id).await
            && track.path.exists()
        {
            let res = ServeFile::new(track.path).oneshot(req).await?;
            return Ok(res.into_response());
        }

        let range_header = req.headers().get(header::RANGE);
        self.stream_remote(id, url_param.as_deref(), range_header)
            .await
    }

    pub async fn probe(&self, id: i64, url_param: Option<String>) -> Result<(), StreamError> {
        if let Some(track) = self.library.get_track(id).await
            && track.path.exists()
        {
            return Ok(());
        }

        self.resolve_stream(id, url_param.as_deref()).await?;
        Ok(())
    }

    pub async fn waveform(&self, id: i64) -> Result<WaveformResponse, StreamError> {
        if let Some(samples) = self.cache.get_waveform(id) {
            return Ok(WaveformResponse { samples });
        }

        let is_soundcloud = self.search_cache.get_soundcloud_track(id).is_some()
            || match self.library.get_track(id).await {
                Some(track) => track.metadata.source_url.as_deref().is_some_and(|url| {
                    SourcePlatform::detect_from_url_str(url) == SourcePlatform::SoundCloud
                }),
                None => false,
            };

        if !is_soundcloud {
            return Err(StreamError::WaveformUnavailable(id));
        }

        let samples = self.soundcloud.track_waveform(id).await?;
        if samples.is_empty() {
            return Err(StreamError::WaveformUnavailable(id));
        }

        self.cache.insert_waveform(id, samples.clone());
        Ok(WaveformResponse { samples })
    }

    async fn stream_remote(
        &self,
        id: i64,
        url: Option<&str>,
        range: Option<&HeaderValue>,
    ) -> Result<Response, StreamError> {
        match self.dispatch(id, url, range).await {
            Ok(res) => Ok(res),
            Err(err) if is_retryable_stream_error(&err) => {
                tracing::debug!(track_id = id, "Cached stream expired, retrying resolution");
                self.cache.remove(id);
                self.dispatch(id, url, range).await
            }
            Err(err) => Err(err),
        }
    }

    async fn dispatch(
        &self,
        id: i64,
        url: Option<&str>,
        range: Option<&HeaderValue>,
    ) -> Result<Response, StreamError> {
        let cached = self.resolve_stream(id, url).await?;

        match cached.target {
            StreamTarget::YouTube(yt) => self.stream_youtube(&yt, range).await,
            StreamTarget::SoundCloud(playlist) => {
                let client = self.http_clients.get_or_create(cached.proxy.clone());
                self.stream_soundcloud(client, playlist, range).await
            }
            StreamTarget::SoundCloudProgressive { url } => {
                let client = self.http_clients.get_or_create(cached.proxy.clone());
                stream_progressive(&client, &url, range).await
            }
        }
    }

    async fn stream_youtube(
        &self,
        info: &AudioStreamResponse,
        range_header: Option<&HeaderValue>,
    ) -> Result<Response, StreamError> {
        let total = info.content_length.unwrap_or(0);
        let range_str = range_header.and_then(|h| h.to_str().ok());
        let byte_range = if total > 0 {
            ByteRange::parse(range_str, total)
        } else {
            ByteRange::Full
        };

        let (start, end, status) = match byte_range {
            ByteRange::Partial(s, e) => (s, Some(e), StatusCode::PARTIAL_CONTENT),
            ByteRange::Unsatisfiable => {
                let res = Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(CONTENT_RANGE, format!("bytes */{total}"))
                    .body(Body::empty())?;
                return Ok(res);
            }
            ByteRange::Full => (0, total.checked_sub(1), StatusCode::OK),
        };

        let mime = if info.mime_type.is_empty() {
            "audio/webm"
        } else {
            &info.mime_type
        };

        let stream = self.youtube.stream(info, start, end).await?;

        let mut builder = Response::builder()
            .status(status)
            .header(CONTENT_TYPE, mime)
            .header(ACCEPT_RANGES, "bytes");

        if let Some(end) = end {
            builder = builder.header(CONTENT_LENGTH, (end - start + 1).to_string());
            if total > 0 && status == StatusCode::PARTIAL_CONTENT {
                builder = builder.header(CONTENT_RANGE, format!("bytes {start}-{end}/{total}"));
            }
        }

        let res = builder.body(Body::from_stream(stream))?;
        Ok(res)
    }

    async fn stream_soundcloud(
        &self,
        client: Client,
        playlist: HlsPlaylist,
        range: Option<&HeaderValue>,
    ) -> Result<Response, StreamError> {
        let res = HlsStreamer::new(client, playlist).stream(range).await?;
        Ok(res)
    }

    async fn resolve_stream(
        &self,
        id: i64,
        url_param: Option<&str>,
    ) -> Result<CachedStream, StreamError> {
        if let Some(cached) = self.cache.get(id) {
            return Ok(cached);
        }

        let cached = match self.detect_platform(id, url_param).await {
            SourcePlatform::YouTube => self.resolve_youtube(id, url_param).await?,
            SourcePlatform::SoundCloud => self.resolve_soundcloud(id).await?,
            SourcePlatform::Local => {
                return Err(StreamError::UnsupportedPlatform(id));
            }
        };

        self.cache.insert(id, cached.clone());
        Ok(cached)
    }

    async fn detect_platform(&self, id: i64, url: Option<&str>) -> SourcePlatform {
        if let Some(url) = url {
            return SourcePlatform::detect_from_url_str(url);
        }
        if self.search_cache.get_youtube_id(id).is_some() {
            return SourcePlatform::YouTube;
        }
        if self.search_cache.get_soundcloud_track(id).is_some() {
            return SourcePlatform::SoundCloud;
        }
        if let Some(track) = self.library.get_track(id).await {
            return SourcePlatform::detect_from_optional_url(track.metadata.source_url.as_deref());
        }
        SourcePlatform::Local
    }

    async fn resolve_youtube(
        &self,
        id: i64,
        url_param: Option<&str>,
    ) -> Result<CachedStream, StreamError> {
        let url = if let Some(u) = url_param {
            u.to_string()
        } else if let Some(vid) = self.search_cache.get_youtube_id(id) {
            format!("https://www.youtube.com/watch?v={vid}")
        } else if let Some(track) = self.library.get_track(id).await
            && let Some(src) = track.metadata.source_url
        {
            src
        } else {
            return Err(StreamError::TrackNotFound(id));
        };

        let (info, proxy) = self.youtube.resolve_stream(&url).await?;
        Ok(CachedStream {
            target: StreamTarget::YouTube(Box::new(info)),
            proxy,
            instant: Instant::now(),
        })
    }

    async fn resolve_soundcloud(&self, id: i64) -> Result<CachedStream, StreamError> {
        let cached_track = self.search_cache.get_soundcloud_track(id);
        let stream = self
            .soundcloud
            .resolve_stream(cached_track.as_ref(), id)
            .await?;
        let StreamSource {
            url,
            stream_type,
            proxy_url,
        } = stream;

        let target = match stream_type {
            StreamType::Hls => {
                let client = self.http_clients.get_or_create(proxy_url.clone());
                let playlist = HlsStreamer::fetch_playlist(&client, &url).await?;
                StreamTarget::SoundCloud(playlist)
            }
            StreamType::Progressive => StreamTarget::SoundCloudProgressive { url },
            StreamType::None => {
                return Err(StreamError::Provider(ProviderError::UnsupportedStream(
                    "SoundCloud stream protocol is missing or unsupported".into(),
                )));
            }
        };

        Ok(CachedStream {
            target,
            proxy: proxy_url,
            instant: Instant::now(),
        })
    }
}

fn is_retryable_stream_error(err: &StreamError) -> bool {
    matches!(err, StreamError::Provider(ProviderError::HlsStreamExpired))
}

async fn stream_progressive(
    client: &Client,
    url: &str,
    range: Option<&HeaderValue>,
) -> Result<Response, StreamError> {
    let mut request = client.get(url);
    if let Some(range) = range.and_then(|value| value.to_str().ok()) {
        request = request.header(RANGE, range);
    }

    let upstream = request.send().await.map_err(ProviderError::from)?;
    let status = upstream.status();
    if !status.is_success() && status.as_u16() != 416 {
        return Err(ProviderError::UpstreamStatus(status.as_u16()).into());
    }
    let status_code = StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);

    let mut builder = Response::builder().status(status_code);
    for name in [CONTENT_TYPE, CONTENT_LENGTH, CONTENT_RANGE, ACCEPT_RANGES] {
        if let Some(value) = upstream.headers().get(&name) {
            builder = builder.header(name, value.clone());
        }
    }

    Ok(builder.body(Body::from_stream(upstream.bytes_stream()))?)
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::{Bytes, to_bytes},
        http::HeaderMap,
        routing::get,
    };

    use super::*;

    async fn mock_audio(headers: HeaderMap) -> Response {
        let body = Bytes::from_static(b"0123456789");
        if let Some(range) = headers.get(RANGE).and_then(|value| value.to_str().ok()) {
            assert_eq!(range, "bytes=2-5");
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(CONTENT_TYPE, "audio/mpeg")
                .header(CONTENT_LENGTH, "4")
                .header(CONTENT_RANGE, "bytes 2-5/10")
                .header(ACCEPT_RANGES, "bytes")
                .body(Body::from(body.slice(2..6)))
                .expect("partial response");
        }

        Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "audio/mpeg")
            .header(CONTENT_LENGTH, "10")
            .header(ACCEPT_RANGES, "bytes")
            .body(Body::from(body))
            .expect("full response")
    }

    async fn mock_unsatisfiable() -> Response {
        Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(CONTENT_RANGE, "bytes */10")
            .body(Body::empty())
            .expect("416 response")
    }

    async fn spawn_mock_audio_server() -> String {
        let app = Router::new()
            .route("/audio", get(mock_audio))
            .route("/unsatisfiable", get(mock_unsatisfiable))
            .route("/missing", get(|| async { StatusCode::NOT_FOUND }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock server");
        let addr = listener.local_addr().expect("mock server addr");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        format!("http://{addr}")
    }

    #[test]
    fn retries_only_expired_stream_errors() {
        assert!(is_retryable_stream_error(&StreamError::Provider(
            ProviderError::HlsStreamExpired
        )));

        for err in [
            StreamError::Provider(ProviderError::DrmProtected),
            StreamError::Provider(ProviderError::UnsupportedStream("unknown".into())),
            StreamError::Provider(ProviderError::UnsupportedHlsEncryption("AES-128".into())),
            StreamError::Provider(ProviderError::UpstreamStatus(403)),
            StreamError::Provider(ProviderError::UnsupportedPlatform(
                "https://example.com".into(),
            )),
            StreamError::TrackNotFound(1),
            StreamError::UnsupportedPlatform(2),
        ] {
            assert!(
                !is_retryable_stream_error(&err),
                "error must not trigger re-resolution: {err:?}"
            );
        }
    }

    #[tokio::test]
    async fn progressive_proxy_forwards_full_and_range_responses() {
        let base = spawn_mock_audio_server().await;
        let client = Client::new();

        let full = stream_progressive(&client, &format!("{base}/audio"), None)
            .await
            .expect("full response");
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(
            full.headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("audio/mpeg")
        );
        assert_eq!(
            full.headers()
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok()),
            Some("10")
        );
        assert_eq!(
            full.headers()
                .get(ACCEPT_RANGES)
                .and_then(|value| value.to_str().ok()),
            Some("bytes")
        );
        let body = to_bytes(full.into_body(), usize::MAX)
            .await
            .expect("full body");
        assert_eq!(body.as_ref(), b"0123456789");

        let range = HeaderValue::from_static("bytes=2-5");
        let partial = stream_progressive(&client, &format!("{base}/audio"), Some(&range))
            .await
            .expect("partial response");
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            partial
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok()),
            Some("4")
        );
        assert_eq!(
            partial
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes 2-5/10")
        );
        let body = to_bytes(partial.into_body(), usize::MAX)
            .await
            .expect("partial body");
        assert_eq!(body.as_ref(), b"2345");
    }

    #[tokio::test]
    async fn progressive_proxy_passes_through_unsatisfiable_range() {
        let base = spawn_mock_audio_server().await;
        let client = Client::new();

        let response = stream_progressive(
            &client,
            &format!("{base}/unsatisfiable"),
            Some(&HeaderValue::from_static("bytes=50-60")),
        )
        .await
        .expect("416 passthrough");
        assert_eq!(response.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes */10")
        );
    }

    #[tokio::test]
    async fn progressive_proxy_maps_upstream_error_status() {
        let base = spawn_mock_audio_server().await;
        let client = Client::new();

        let err = match stream_progressive(&client, &format!("{base}/missing"), None).await {
            Ok(_) => panic!("expected upstream error"),
            Err(err) => err,
        };
        assert!(matches!(
            err,
            StreamError::Provider(ProviderError::UpstreamStatus(404))
        ));
    }
}
