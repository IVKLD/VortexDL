use axum::{
    body::Body,
    extract::Request,
    http::{
        HeaderValue, StatusCode,
        header::{self, ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE},
    },
    response::{IntoResponse, Response},
};
use tower::ServiceExt;
use tower_http::services::ServeFile;
use yt_audio_downloader::AudioStreamResponse;

use crate::{
    domain::SourcePlatform,
    library::LibraryService,
    providers::{ProviderError, SoundCloudProvider, YouTubeProvider},
    search::SearchCache,
    stream::{
        ByteRange, WaveformResponse,
        cache::{CachedStream, StreamCache, StreamTarget},
        error::StreamError,
    },
};

mod resolve;
#[cfg(test)]
mod tests;

#[derive(Clone)]
pub struct StreamService {
    library: LibraryService,
    cache: StreamCache,
    search_cache: SearchCache,
    soundcloud: SoundCloudProvider,
    youtube: YouTubeProvider,
}

impl StreamService {
    pub fn new(
        library: LibraryService,
        cache: StreamCache,
        search_cache: SearchCache,
        soundcloud: SoundCloudProvider,
        youtube: YouTubeProvider,
    ) -> Self {
        Self {
            library,
            cache,
            search_cache,
            soundcloud,
            youtube,
        }
    }

    async fn existing_local_path(&self, id: i64) -> Option<std::path::PathBuf> {
        let track = self.library.get_track(id).await?;
        tokio::fs::try_exists(&track.path)
            .await
            .ok()
            .filter(|&exists| exists)
            .map(|_| track.path)
    }

    pub async fn serve(
        &self,
        id: i64,
        url_param: Option<String>,
        req: Request,
    ) -> Result<Response, StreamError> {
        if let Some(path) = self.existing_local_path(id).await {
            let res = ServeFile::new(path).oneshot(req).await?;
            return Ok(res.into_response());
        }

        let range_header = req.headers().get(header::RANGE);
        self.stream_remote(id, url_param.as_deref(), range_header)
            .await
    }

    pub async fn probe(&self, id: i64, url_param: Option<String>) -> Result<(), StreamError> {
        if self.existing_local_path(id).await.is_some() {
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
                if let Err(reset_err) = self.soundcloud.invalidate_hls_cache().await {
                    tracing::warn!(
                        track_id = id,
                        "Failed to reset SoundCloud stream cache: {reset_err}"
                    );
                    return Err(err);
                }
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
        let cached: CachedStream = self.resolve_stream(id, url).await?;

        match cached.target {
            StreamTarget::YouTube { info, proxy_url } => {
                self.stream_youtube(&info, proxy_url.as_deref(), range)
                    .await
            }
            StreamTarget::SoundCloud(source) => {
                let range_str = range.and_then(|value| value.to_str().ok());
                let res = self.soundcloud.stream_source(&source, range_str).await?;
                let status =
                    StatusCode::from_u16(res.status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
                let mut builder = Response::builder().status(status);
                for (name, value) in &res.headers {
                    builder = builder.header(name.as_str(), value.as_bytes());
                }
                Ok(builder.body(Body::from_stream(res.body))?)
            }
        }
    }
}

fn is_retryable_stream_error(err: &StreamError) -> bool {
    matches!(
        err,
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::HlsStreamExpired
                | soundcloud_rs::Error::UpstreamStatus(401 | 403)
        ))
    )
}

impl StreamService {
    pub(super) async fn stream_youtube(
        &self,
        info: &AudioStreamResponse,
        proxy_url: Option<&str>,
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

        let stream = self
            .youtube
            .stream_from_info(info, start, end, proxy_url)
            .await?;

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
}
