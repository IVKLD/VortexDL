use serde::Deserialize;
pub use soundcloud_rs::TranscodingKind;
use soundcloud_rs::{PROTOCOL_ENCRYPTED, PROTOCOL_HLS, PROTOCOL_PROGRESSIVE, StreamType, Track};

use super::protocols::{is_ready_playable_transcoding, track_transcodings};

/// Minimal adapters over SoundCloud's raw JSON response.
///
/// `soundcloud-rs` collapses every unknown protocol into `StreamType::None`,
/// which makes it impossible to distinguish DRM streams from protocols the
/// player simply does not understand yet. Parsing the raw protocol string keeps
/// that distinction explicit in this crate.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTrack {
    pub media: Option<RawMedia>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawMedia {
    pub transcodings: Option<Vec<RawTranscoding>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTranscoding {
    pub url: Option<String>,
    pub preset: Option<String>,
    pub snipped: Option<bool>,
    pub format: Option<RawFormat>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawFormat {
    pub protocol: Option<String>,
}

impl RawTranscoding {
    pub fn protocol(&self) -> Option<&str> {
        self.format
            .as_ref()
            .and_then(|format| format.protocol.as_deref())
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
    track_transcodings(track)
        .iter()
        .any(is_ready_playable_transcoding)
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
