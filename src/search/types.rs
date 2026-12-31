use serde::{Deserialize, Serialize};
use soundcloud_rs::Track as SoundCloudTrack;
use utoipa::ToSchema;
use yt_audio_downloader::VideoMetadata;

use super::error::SearchError;
use crate::{
    domain::{self, TrackRestriction},
    providers::soundcloud::restriction::soundcloud_track_restriction,
};

#[derive(Debug, Deserialize, Serialize, ToSchema, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum SearchProviderParam {
    Youtube,
    Soundcloud,
}

impl SearchProviderParam {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Soundcloud => "soundcloud",
        }
    }
}

#[derive(Debug, Deserialize, Serialize, ToSchema, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum SearchDurationFilter {
    Any,
    Short,
    Medium,
    Long,
    Epic,
}

impl SearchDurationFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Short => "short",
            Self::Medium => "medium",
            Self::Long => "long",
            Self::Epic => "epic",
        }
    }

    pub fn matches(self, duration_seconds: u64) -> bool {
        match self {
            Self::Short => duration_seconds < 120,
            Self::Medium => (120..=600).contains(&duration_seconds),
            Self::Long => (601..=1800).contains(&duration_seconds),
            Self::Epic => duration_seconds > 1800,
            Self::Any => true,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub query: String,
    pub limit: Option<i32>,
    pub offset: Option<i32>,
    pub provider: Option<SearchProviderParam>,
    pub duration: Option<SearchDurationFilter>,
}

pub(crate) fn normalize_query_params(
    query: &str,
    limit: Option<i32>,
    offset: Option<i32>,
) -> Result<(&str, usize, usize), SearchError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(SearchError::EmptyQuery);
    }
    let limit = (limit.unwrap_or(20).max(1) as usize).min(100);
    let offset = offset.unwrap_or(0).max(0) as usize;
    Ok((trimmed, limit, offset))
}

#[derive(Debug, Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SearchTrackItem {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub artwork_url: Option<String>,
    pub duration: Option<i64>,
    pub playback_count: Option<i64>,
    pub permalink_url: Option<String>,
    pub genre: Option<String>,
    pub restriction: Option<TrackRestriction>,
}

impl SearchTrackItem {
    pub fn from_youtube_meta(meta: &VideoMetadata) -> (i64, String, Self) {
        let discovered = domain::DiscoveredTrack::from(meta);
        let id = discovered.id;
        let mut item = Self::from_discovered_track(discovered);
        item.playback_count = Some(meta.view_count as i64);
        (id, meta.id.clone(), item)
    }

    pub fn from_soundcloud_track(id: i64, track: SoundCloudTrack) -> Self {
        let artist = track
            .user
            .as_ref()
            .and_then(|u| u.username.clone())
            .unwrap_or_else(|| "Unknown".to_string());
        let artwork_url = track.artwork_url_with_size("t200x200");
        let restriction = soundcloud_track_restriction(&track);

        Self {
            id,
            title: track.title.unwrap_or_default(),
            artist,
            artwork_url,
            duration: track.duration,
            playback_count: track.playback_count,
            permalink_url: track.permalink_url,
            genre: track.genre,
            restriction,
        }
    }

    pub fn from_discovered_track(track: domain::DiscoveredTrack) -> Self {
        let domain::DiscoveredTrack {
            id,
            title,
            artist,
            artwork_url,
            permalink_url,
            duration_ms,
            ..
        } = track;

        Self {
            id,
            title,
            artist,
            artwork_url: artwork_url.map(|url| url.to_string()),
            duration: duration_ms.map(|ms| ms as i64),
            playback_count: None,
            permalink_url: permalink_url.map(|url| url.to_string()),
            genre: None,
            restriction: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use soundcloud_rs::Track;

    use super::SearchTrackItem;
    use crate::domain::TrackRestriction;

    #[test]
    fn serializes_restriction_contract_for_frontend() {
        let cases = [
            (
                "drm",
                json!({
                    "id": 1,
                    "title": "DRM",
                    "policy": "ALLOW",
                    "media": { "transcodings": [
                        { "format": { "protocol": "cbc-encrypted-hls" } }
                    ] }
                }),
                Some("drm"),
            ),
            (
                "go_plus",
                json!({
                    "id": 2,
                    "title": "Go+",
                    "policy": "BLOCK",
                    "media": { "transcodings": [] }
                }),
                Some("go_plus"),
            ),
            (
                "playable",
                json!({
                    "id": 3,
                    "title": "Playable",
                    "policy": "ALLOW",
                    "media": { "transcodings": [
                        { "format": { "protocol": "hls" } }
                    ] }
                }),
                None,
            ),
        ];

        for (name, payload, expected) in cases {
            let track: Track = serde_json::from_value(payload).expect("track");
            let item = serde_json::to_value(SearchTrackItem::from_soundcloud_track(1, track))
                .expect("json");
            assert_eq!(item["restriction"].as_str(), expected, "{name}");
        }
        assert_eq!(
            serde_json::from_value::<TrackRestriction>(json!("go_plus")).expect("enum"),
            TrackRestriction::GoPlus
        );
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub tracks: Vec<SearchTrackItem>,
    pub has_more: bool,
}

impl SearchResponse {
    pub fn empty() -> Self {
        Self {
            tracks: Vec::new(),
            has_more: false,
        }
    }
}
