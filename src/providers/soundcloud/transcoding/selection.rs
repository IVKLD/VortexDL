use soundcloud_rs::PRESET_ABR_SQ;

use super::{PlayableKind, RawTrack, TranscodingCandidate, TranscodingKind};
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

    #[test]
    fn prefers_progressive_over_hls_and_filters_unplayable_entries() {
        let track: RawTrack = serde_json::from_value(json!({
            "media": { "transcodings": [
                { "url": "/1", "preset": "mp3_128", "snipped": false, "format": { "protocol": "progressive" } },
                { "url": "/2", "preset": "aac_160k", "snipped": false, "format": { "protocol": "hls" } },
                { "url": "/3", "preset": "abr_sq", "snipped": false, "format": { "protocol": "hls" } },
                { "url": "/4", "preset": "aac_96k", "snipped": false, "format": { "protocol": "hls" } },
                { "url": "/5", "preset": "aac_64k", "snipped": true, "format": { "protocol": "hls" } },
                { "url": null, "preset": "aac_32k", "snipped": false, "format": { "protocol": "hls" } }
            ] }
        }))
        .expect("raw track");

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
        let track: RawTrack = serde_json::from_value(json!({
            "media": { "transcodings": [
                { "url": "/1", "preset": "aac_160k", "snipped": false, "format": { "protocol": "cbc-encrypted-hls" } },
                { "url": "/2", "preset": "aac_96k", "snipped": false, "format": { "protocol": "ctr-encrypted-hls" } },
                { "url": "/3", "preset": "abr_sq", "snipped": true, "format": { "protocol": "cbc-encrypted-hls" } }
            ] }
        }))
        .expect("raw track");

        assert!(matches!(
            select_transcoding_candidates(&track),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn unsupported_only_track_returns_unsupported_stream_error() {
        let track: RawTrack = serde_json::from_value(json!({
            "media": { "transcodings": [
                { "url": "/1", "preset": "aac_160k", "snipped": false, "format": { "protocol": "dash" } },
                { "url": "/2", "preset": "aac_96k", "snipped": false, "format": {} }
            ] }
        }))
        .expect("raw track");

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
        let track: RawTrack = serde_json::from_value(json!({
            "media": { "transcodings": [
                { "url": "/1", "preset": "aac_160k", "snipped": false, "format": { "protocol": "dash" } },
                { "url": "/2", "preset": "aac_96k", "snipped": false, "format": { "protocol": "ctr-encrypted-hls" } }
            ] }
        }))
        .expect("raw track");

        assert!(matches!(
            select_transcoding_candidates(&track),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn snipped_only_track_falls_back_to_preview() {
        // Tracks with `policy: "SNIP"` expose only snipped previews.
        let track: RawTrack = serde_json::from_value(json!({
            "media": { "transcodings": [
                { "url": "/1", "preset": "mp3_1_0", "snipped": true, "format": { "protocol": "hls" } },
                { "url": "/2", "preset": "mp3_1_0", "snipped": true, "format": { "protocol": "progressive" } }
            ] }
        }))
        .expect("raw track");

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
