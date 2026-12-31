use super::{PRESET_ABR_SQ, PlayableKind, RawTrack, TranscodingCandidate, TranscodingKind};
use crate::providers::ProviderError;

/// Select playable transcodings, preferring progressive streams over HLS
/// (which serves only as a fallback) while keeping the original order inside
/// each group.
pub fn select_transcoding_candidates(
    track: &RawTrack,
) -> Result<Vec<TranscodingCandidate<'_>>, ProviderError> {
    let transcodings = track
        .media
        .as_ref()
        .and_then(|media| media.transcodings.as_deref())
        .unwrap_or(&[]);

    let (mut hls, mut progressive) = (Vec::new(), Vec::new());
    let (mut preview_hls, mut preview_progressive) = (Vec::new(), Vec::new());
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

        let kind = match kind {
            TranscodingKind::Hls => PlayableKind::Hls,
            TranscodingKind::Progressive => PlayableKind::Progressive,
            TranscodingKind::Drm | TranscodingKind::Unsupported(_) => continue,
        };
        let candidate = TranscodingCandidate { transcoding, kind };
        // `snipped` marks a short preview. Prefer full renditions, but tracks
        // with `policy: "SNIP"` only expose previews, so keep them as fallback.
        let target = match (transcoding.snipped.unwrap_or(false), kind) {
            (false, PlayableKind::Hls) => &mut hls,
            (false, PlayableKind::Progressive) => &mut progressive,
            (true, PlayableKind::Hls) => &mut preview_hls,
            (true, PlayableKind::Progressive) => &mut preview_progressive,
        };
        target.push(candidate);
    }

    let mut candidates = progressive;
    candidates.extend(hls);
    if candidates.is_empty() {
        candidates.extend(preview_progressive);
        candidates.extend(preview_hls);
    }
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

    use super::{
        super::{PlayableKind, RawTrack},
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

    #[test]
    fn prefers_progressive_over_hls_and_filters_unplayable_entries() {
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
                (PlayableKind::Progressive, Some("mp3_128")),
                (PlayableKind::Hls, Some("aac_160k")),
                (PlayableKind::Hls, Some("aac_96k")),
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
    fn snipped_only_track_falls_back_to_preview() {
        // Tracks with `policy: "SNIP"` expose only snipped previews.
        let track = raw_track(vec![
            raw_transcoding(Some("hls"), "mp3_1_0", true, Some("/1")),
            raw_transcoding(Some("progressive"), "mp3_1_0", true, Some("/2")),
        ]);

        let candidates = select_transcoding_candidates(&track).expect("preview candidates");
        let selected: Vec<_> = candidates
            .iter()
            .map(|candidate| (candidate.kind, candidate.transcoding.url.as_deref()))
            .collect();
        assert_eq!(
            selected,
            vec![
                (PlayableKind::Progressive, Some("/2")),
                (PlayableKind::Hls, Some("/1")),
            ]
        );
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
}
