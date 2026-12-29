use serde::Deserialize;
use soundcloud_rs::{StreamType, Track};

use crate::providers::ProviderError;

const PROTOCOL_HLS: &str = "hls";
const PROTOCOL_PROGRESSIVE: &str = "progressive";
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
/// tracks containing only `None`/snipped/adaptive/URL-less entries must be
/// refetched as raw JSON.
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
                    && !transcoding.snipped.unwrap_or(false)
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

/// Select playable transcodings, preferring HLS over progressive while keeping
/// the original order inside each group.
pub fn select_transcoding_candidates(
    track: &RawTrack,
) -> Result<Vec<TranscodingCandidate<'_>>, ProviderError> {
    let transcodings = track
        .media
        .as_ref()
        .and_then(|media| media.transcodings.as_deref())
        .unwrap_or(&[]);

    let mut hls = Vec::new();
    let mut progressive = Vec::new();
    let mut saw_drm = false;
    let mut unsupported_protocols: Vec<String> = Vec::new();

    for transcoding in transcodings {
        let kind = TranscodingKind::parse(transcoding.protocol());
        match &kind {
            TranscodingKind::Drm => {
                saw_drm = true;
                continue;
            }
            TranscodingKind::Unsupported(protocol) => {
                let label = if protocol.is_empty() {
                    "<missing>"
                } else {
                    protocol.as_str()
                };
                if !unsupported_protocols
                    .iter()
                    .any(|known| known.as_str() == label)
                {
                    unsupported_protocols.push(label.to_string());
                }
                continue;
            }
            TranscodingKind::Hls | TranscodingKind::Progressive => {}
        }

        // `snipped` marks a short preview, not the full track.
        if transcoding.snipped.unwrap_or(false) {
            continue;
        }
        // `abr_sq` is SoundCloud's adaptive-bitrate preset, not a fixed
        // downloadable rendition; soundcloud-rs skips it as well.
        if transcoding.preset.as_deref() == Some(PRESET_ABR_SQ) {
            continue;
        }
        if !transcoding
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty())
        {
            continue;
        }

        match kind {
            TranscodingKind::Hls => hls.push(TranscodingCandidate {
                transcoding,
                kind: PlayableKind::Hls,
            }),
            TranscodingKind::Progressive => progressive.push(TranscodingCandidate {
                transcoding,
                kind: PlayableKind::Progressive,
            }),
            TranscodingKind::Drm | TranscodingKind::Unsupported(_) => {}
        }
    }

    let mut candidates = hls;
    candidates.extend(progressive);
    if !candidates.is_empty() {
        return Ok(candidates);
    }

    if saw_drm {
        return Err(ProviderError::DrmProtected);
    }
    if !unsupported_protocols.is_empty() {
        return Err(ProviderError::UnsupportedStream(format!(
            "SoundCloud track uses unsupported stream protocol(s): {}",
            unsupported_protocols.join(", ")
        )));
    }

    Err(soundcloud_rs::Error::NoPlayableStream.into())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use soundcloud_rs::{Media, StreamType, Track, Transcoding, TranscodingFormat};

    use super::{
        PlayableKind, RawTrack, TranscodingKind, cached_track_has_playable_protocol,
        select_transcoding_candidates,
    };
    use crate::providers::ProviderError;

    fn raw_track(transcodings: Vec<serde_json::Value>) -> RawTrack {
        serde_json::from_value(json!({
            "media": { "transcodings": transcodings }
        }))
        .expect("raw track")
    }

    fn raw_transcoding(
        protocol: Option<&str>,
        preset: &str,
        snipped: bool,
        url: Option<&str>,
    ) -> serde_json::Value {
        json!({
            "url": url,
            "preset": preset,
            "snipped": snipped,
            "format": { "protocol": protocol }
        })
    }

    fn cached_transcoding(
        protocol: Option<StreamType>,
        preset: &str,
        snipped: bool,
        url: Option<&str>,
    ) -> Transcoding {
        Transcoding {
            url: url.map(str::to_string),
            preset: Some(preset.to_string()),
            snipped: Some(snipped),
            format: Some(TranscodingFormat {
                protocol,
                mime_type: None,
            }),
            ..Default::default()
        }
    }

    fn cached_track(transcodings: Vec<Transcoding>) -> Track {
        Track {
            media: Some(Media {
                transcodings: Some(transcodings),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn classifies_real_soundcloud_protocol_strings() {
        let cases = [
            ("hls", TranscodingKind::Hls),
            ("progressive", TranscodingKind::Progressive),
            ("cbc-encrypted-hls", TranscodingKind::Drm),
            ("ctr-encrypted-hls", TranscodingKind::Drm),
            ("dash", TranscodingKind::Unsupported("dash".to_string())),
        ];

        for (raw, expected) in cases {
            assert_eq!(
                TranscodingKind::parse(Some(raw)),
                expected,
                "protocol {raw}"
            );
        }

        assert_eq!(
            TranscodingKind::parse(None),
            TranscodingKind::Unsupported(String::new())
        );
        assert_eq!(
            TranscodingKind::parse(Some("  ")),
            TranscodingKind::Unsupported(String::new())
        );
    }

    #[test]
    fn deserializes_raw_track_and_classifies_protocols() {
        let payload = json!({
            "id": 42,
            "title": "ignored field",
            "media": {
                "transcodings": [
                    {
                        "url": "https://api.example/1",
                        "preset": "aac_160k",
                        "format": { "protocol": "hls", "mime_type": "audio/mpegurl" }
                    },
                    {
                        "url": "https://api.example/2",
                        "preset": "mp3_128",
                        "format": { "protocol": "progressive" }
                    },
                    {
                        "url": "https://api.example/3",
                        "preset": "aac_160k",
                        "format": { "protocol": "cbc-encrypted-hls" }
                    },
                    {
                        "url": "https://api.example/4",
                        "preset": "aac_160k",
                        "format": { "protocol": "ctr-encrypted-hls" }
                    },
                    {
                        "url": "https://api.example/5",
                        "preset": "aac_160k",
                        "format": { "protocol": "dash" }
                    },
                    {
                        "url": "https://api.example/6",
                        "preset": "aac_160k",
                        "format": {}
                    }
                ]
            }
        });

        let track: RawTrack = serde_json::from_value(payload).expect("raw track");
        let protocols: Vec<_> = track
            .media
            .as_ref()
            .and_then(|media| media.transcodings.as_ref())
            .expect("transcodings")
            .iter()
            .map(|transcoding| TranscodingKind::parse(transcoding.protocol()))
            .collect();

        assert_eq!(
            protocols,
            vec![
                TranscodingKind::Hls,
                TranscodingKind::Progressive,
                TranscodingKind::Drm,
                TranscodingKind::Drm,
                TranscodingKind::Unsupported("dash".to_string()),
                TranscodingKind::Unsupported(String::new()),
            ]
        );
    }

    #[test]
    fn prefers_hls_over_progressive_and_filters_unplayable_entries() {
        let track = raw_track(vec![
            raw_transcoding(Some("progressive"), "mp3_128", false, Some("/1")),
            raw_transcoding(Some("hls"), "aac_160k", false, Some("/2")),
            raw_transcoding(Some("hls"), "abr_sq", false, Some("/3")),
            raw_transcoding(Some("hls"), "aac_96k", false, Some("/4")),
            raw_transcoding(Some("hls"), "aac_64k", true, Some("/5")),
            raw_transcoding(Some("hls"), "aac_32k", false, None),
        ]);

        let candidates = select_transcoding_candidates(&track).expect("candidates");
        let selected: Vec<_> = candidates
            .iter()
            .map(|candidate| (candidate.kind, candidate.transcoding.preset.as_deref()))
            .collect();

        assert_eq!(
            selected,
            vec![
                (PlayableKind::Hls, Some("aac_160k")),
                (PlayableKind::Hls, Some("aac_96k")),
                (PlayableKind::Progressive, Some("mp3_128")),
            ]
        );
    }

    #[test]
    fn drm_only_track_returns_drm_error() {
        let track = raw_track(vec![
            raw_transcoding(Some("cbc-encrypted-hls"), "aac_160k", false, Some("/1")),
            raw_transcoding(Some("ctr-encrypted-hls"), "aac_96k", false, Some("/2")),
            raw_transcoding(Some("cbc-encrypted-hls"), "abr_sq", true, Some("/3")),
        ]);

        assert!(matches!(
            select_transcoding_candidates(&track),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn unsupported_only_track_returns_unsupported_stream_error() {
        let track = raw_track(vec![
            raw_transcoding(Some("dash"), "aac_160k", false, Some("/1")),
            raw_transcoding(None, "aac_96k", false, Some("/2")),
        ]);

        match select_transcoding_candidates(&track) {
            Err(ProviderError::UnsupportedStream(message)) => {
                assert!(message.contains("dash"));
                assert!(message.contains("<missing>"));
            }
            other => panic!("expected unsupported stream error, got {other:?}"),
        }
    }

    #[test]
    fn drm_takes_priority_over_unsupported_protocols() {
        let track = raw_track(vec![
            raw_transcoding(Some("dash"), "aac_160k", false, Some("/1")),
            raw_transcoding(Some("ctr-encrypted-hls"), "aac_96k", false, Some("/2")),
        ]);

        assert!(matches!(
            select_transcoding_candidates(&track),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn snipped_only_track_returns_no_playable_stream() {
        let track = raw_track(vec![raw_transcoding(
            Some("hls"),
            "aac_160k",
            true,
            Some("/1"),
        )]);

        assert!(matches!(
            select_transcoding_candidates(&track),
            Err(ProviderError::SoundCloud(
                soundcloud_rs::Error::NoPlayableStream
            ))
        ));
    }

    #[test]
    fn missing_transcodings_returns_no_playable_stream() {
        let track = RawTrack::default();
        assert!(matches!(
            select_transcoding_candidates(&track),
            Err(ProviderError::SoundCloud(
                soundcloud_rs::Error::NoPlayableStream
            ))
        ));
    }

    #[test]
    fn cached_track_is_usable_only_with_playable_known_protocol() {
        assert!(cached_track_has_playable_protocol(&cached_track(vec![
            cached_transcoding(Some(StreamType::Hls), "aac_160k", false, Some("/1")),
        ])));
        assert!(cached_track_has_playable_protocol(&cached_track(vec![
            cached_transcoding(Some(StreamType::None), "aac_160k", false, Some("/1")),
            cached_transcoding(Some(StreamType::Progressive), "mp3_128", false, Some("/2")),
        ])));
        assert!(!cached_track_has_playable_protocol(&cached_track(vec![
            cached_transcoding(Some(StreamType::None), "aac_160k", false, Some("/1")),
        ])));
        assert!(!cached_track_has_playable_protocol(&cached_track(vec![
            cached_transcoding(Some(StreamType::Hls), "aac_160k", true, Some("/1")),
        ])));
        assert!(!cached_track_has_playable_protocol(&cached_track(vec![
            cached_transcoding(Some(StreamType::Hls), "abr_sq", false, Some("/1")),
        ])));
        assert!(!cached_track_has_playable_protocol(&cached_track(vec![
            cached_transcoding(Some(StreamType::Hls), "aac_160k", false, None),
        ])));
        assert!(!cached_track_has_playable_protocol(&cached_track(vec![])));
    }

    #[test]
    fn converts_cached_track_to_raw_track() {
        let cached = cached_track(vec![
            cached_transcoding(Some(StreamType::Progressive), "mp3_128", false, Some("/1")),
            cached_transcoding(Some(StreamType::Hls), "aac_160k", false, Some("/2")),
        ]);
        let raw = RawTrack::from(&cached);
        let candidates = select_transcoding_candidates(&raw).expect("candidates");
        let selected: Vec<_> = candidates.iter().map(|candidate| candidate.kind).collect();
        assert_eq!(selected, vec![PlayableKind::Hls, PlayableKind::Progressive]);
    }
}
