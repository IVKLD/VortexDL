use std::time::Instant;

use soundcloud_rs::StreamType;

use crate::{
    domain::SourcePlatform,
    providers::ProviderError,
    stream::{
        cache::{CachedStream, StreamTarget},
        error::StreamError,
        service::StreamService,
    },
};

impl StreamService {
    pub(super) async fn resolve_stream(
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

        let (info, proxy_url) = self.youtube.resolve_stream(&url).await?;
        Ok(CachedStream {
            target: StreamTarget::YouTube {
                info: Box::new(info),
                proxy_url,
            },
            instant: Instant::now(),
        })
    }

    async fn resolve_soundcloud(&self, id: i64) -> Result<CachedStream, StreamError> {
        let cached_track = self.search_cache.get_soundcloud_track(id);
        let stream = self
            .soundcloud
            .resolve_stream(cached_track.as_ref(), id)
            .await?;

        if stream.stream_type == StreamType::None {
            return Err(StreamError::Provider(ProviderError::UnsupportedStream(
                "SoundCloud stream protocol is missing or unsupported".into(),
            )));
        }

        Ok(CachedStream {
            target: StreamTarget::SoundCloud(stream),
            instant: Instant::now(),
        })
    }
}
