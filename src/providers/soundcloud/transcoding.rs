use serde::Deserialize;
use soundcloud_rs::{StreamType, Track};

const PROTOCOL_HLS: &str = "hls";
const PROTOCOL_PROGRESSIVE: &str = "progressive";
const PROTOCOL_ENCRYPTED: &str = "encrypted";
const PRESET_ABR_SQ: &str = "abr_sq";

/// Minimal adapters over SoundCloud's raw JSON response.
///
/// `soundcloud-rs` collapses every unknown protocol into `StreamType::None`,
/// which makes it impossible to distinguish DRM streams from protocols the
/// player simply does not understand yet. Parsing the raw protocol string keeps
/// that distinction explicit in this crate.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTrack {
    #[serde(default)]
    pub media: Option<RawMedia>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawMedia {
    #[serde(default)]
    pub transcodings: Option<Vec<RawTranscoding>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTranscoding {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub snipped: Option<bool>,
    #[serde(default)]
    pub format: Option<RawFormat>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawFormat {
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
}

impl RawTranscoding {
    pub fn protocol(&self) -> Option<&str> {
        self.format
            .as_ref()
            .and_then(|format| format.protocol.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscodingKind {
    Hls,
    Progressive,
    Drm,
    Unsupported(String),
}

impl TranscodingKind {
    pub fn parse(protocol: Option<&str>) -> Self {
        let Some(protocol) = protocol.map(str::trim).filter(|p| !p.is_empty()) else {
            return Self::Unsupported(String::new());
        };

        let normalized = protocol.to_ascii_lowercase();
        if normalized == PROTOCOL_HLS {
            Self::Hls
        } else if normalized == PROTOCOL_PROGRESSIVE {
            Self::Progressive
        } else if normalized.contains("encrypted") {
            // Covers `cbc-encrypted-hls`, `ctr-encrypted-hls`, and future
            // encrypted SoundCloud protocol variants.
            Self::Drm
        } else {
            Self::Unsupported(protocol.to_string())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayableKind {
    Hls,
    Progressive,
}

impl PlayableKind {
    pub fn stream_type(self) -> StreamType {
        match self {
            Self::Hls => StreamType::Hls,
            Self::Progressive => StreamType::Progressive,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TranscodingCandidate<'a> {
    pub transcoding: &'a RawTranscoding,
    pub kind: PlayableKind,
}

/// Whether a cached SoundCloud `Track` still contains enough protocol
/// information to resolve a stream without refetching it.
///
/// `StreamType::None` can mean either DRM or an unknown protocol, so cached
/// tracks containing only `None`/adaptive/URL-less entries must be refetched
/// as raw JSON. Snipped preview entries are still playable as a fallback.
pub fn cached_track_has_playable_protocol(track: &Track) -> bool {
    track
        .media
        .as_ref()
        .and_then(|media| media.transcodings.as_deref())
        .is_some_and(|transcodings| {
            transcodings.iter().any(|transcoding| {
                let protocol = transcoding
                    .format
                    .as_ref()
                    .and_then(|format| format.protocol.as_ref());
                matches!(protocol, Some(StreamType::Hls | StreamType::Progressive))
                    && transcoding.preset.as_deref() != Some(PRESET_ABR_SQ)
                    && transcoding
                        .url
                        .as_deref()
                        .is_some_and(|url| !url.trim().is_empty())
            })
        })
}

impl From<&Track> for RawTrack {
    fn from(track: &Track) -> Self {
        let media = track.media.as_ref().map(|media| RawMedia {
            transcodings: media.transcodings.as_ref().map(|transcodings| {
                transcodings
                    .iter()
                    .map(|transcoding| RawTranscoding {
                        url: transcoding.url.clone(),
                        preset: transcoding.preset.clone(),
                        snipped: transcoding.snipped,
                        format: transcoding.format.as_ref().map(|format| RawFormat {
                            protocol: match format.protocol.as_ref() {
                                Some(StreamType::Hls) => Some(PROTOCOL_HLS.to_string()),
                                Some(StreamType::Progressive) => {
                                    Some(PROTOCOL_PROGRESSIVE.to_string())
                                }
                                Some(StreamType::Encrypted) => Some(PROTOCOL_ENCRYPTED.to_string()),
                                // All unknown protocols were collapsed to `None` by the SDK.
                                Some(StreamType::None) | None => None,
                            },
                            mime_type: format.mime_type.clone(),
                        }),
                    })
                    .collect()
            }),
        });
        Self { media }
    }
}

mod selection;
#[cfg(test)]
mod tests;

pub use selection::select_transcoding_candidates;
