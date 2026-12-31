use serde::{Deserialize, Serialize};
use soundcloud_rs::Track;
use url::Url;
use yt_audio_downloader::{models::VideoMetadata, youtube_id_to_i64};

use crate::domain::{SourcePlatform, track_name::parse_track_metadata};

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct TrackMetadata {
    pub id: i64,
    pub artist: String,
    pub title: String,
    pub artwork_url: Option<String>,
    pub source_url: Option<String>,
    pub platform: SourcePlatform,
}

#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DiscoveredTrack {
    pub id: i64,
    pub title: String,
    pub artist: String,
    #[schema(value_type = Option<String>)]
    pub artwork_url: Option<Url>,
    #[schema(value_type = Option<String>)]
    pub permalink_url: Option<Url>,
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub platform: SourcePlatform,
}

impl DiscoveredTrack {
    pub fn from_track(track: Track) -> Option<Self> {
        let id = track.id?;
        let uploader = track
            .user
            .as_ref()
            .and_then(|u| u.username.as_deref())
            .unwrap_or("Unknown");
        let raw_title = track.title.as_deref().unwrap_or("Unknown");
        let (artist, title) = parse_track_metadata(raw_title, uploader);
        let artwork_url = track
            .artwork_url_with_size("t1080x1080")
            .and_then(|s| Url::parse(&s).ok());
        let permalink_url = track.permalink_url.and_then(|s| Url::parse(&s).ok());
        let duration_ms = track.duration.map(|d| d as u64);

        Some(Self {
            id,
            title,
            artist,
            artwork_url,
            permalink_url,
            duration_ms,
            platform: SourcePlatform::SoundCloud,
        })
    }
}

impl From<&VideoMetadata> for DiscoveredTrack {
    fn from(meta: &VideoMetadata) -> Self {
        let id = youtube_id_to_i64(&meta.id);
        let permalink_url =
            Url::parse(&format!("https://www.youtube.com/watch?v={}", meta.id)).ok();
        let artwork_url = meta
            .thumbnail_url
            .as_deref()
            .and_then(|u| Url::parse(u).ok());
        let (artist, title) = parse_track_metadata(&meta.title, &meta.author);
        Self {
            id,
            title,
            artist,
            artwork_url,
            permalink_url,
            duration_ms: Some(meta.duration_seconds.saturating_mul(1000)),
            platform: SourcePlatform::YouTube,
        }
    }
}
