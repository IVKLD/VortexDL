use soundcloud_rs::{StreamType, Track};

use crate::domain::TrackRestriction;

const POLICY_BLOCK: &str = "BLOCK";
const ACCESS_BLOCKED: &str = "blocked";

/// Classifies SoundCloud playback restrictions from an already-fetched track.
///
/// Search and playlist responses include `policy`, `access` and
/// `media.transcodings`, so no extra per-track requests are needed.
/// Snipped previews (`policy: SNIP`, `snipped: true`) stay playable and are not
/// classified as restricted.
pub fn soundcloud_track_restriction(track: &Track) -> Option<TrackRestriction> {
    let transcodings = track
        .media
        .as_ref()
        .and_then(|media| media.transcodings.as_deref())
        .unwrap_or(&[]);

    let has_encrypted = transcodings.iter().any(|transcoding| {
        let protocol = transcoding
            .format
            .as_ref()
            .and_then(|format| format.protocol.as_ref());
        matches!(protocol, Some(StreamType::Encrypted))
    });
    let has_playable = transcodings.iter().any(|transcoding| {
        let protocol = transcoding
            .format
            .as_ref()
            .and_then(|format| format.protocol.as_ref());
        matches!(protocol, Some(StreamType::Hls | StreamType::Progressive))
    });

    if has_encrypted && !has_playable {
        return Some(TrackRestriction::Drm);
    }

    let blocked_policy = track
        .policy
        .as_deref()
        .is_some_and(|policy| policy.eq_ignore_ascii_case(POLICY_BLOCK));
    let blocked_access = track
        .access
        .as_deref()
        .is_some_and(|access| access.eq_ignore_ascii_case(ACCESS_BLOCKED));

    if blocked_policy || blocked_access {
        return Some(TrackRestriction::GoPlus);
    }

    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use soundcloud_rs::Track;

    use super::soundcloud_track_restriction;
    use crate::domain::TrackRestriction;

    fn track_from_json(value: serde_json::Value) -> Track {
        serde_json::from_value(value).expect("valid soundcloud track")
    }

    fn track_with_protocols(protocols: &[&str], policy: Option<&str>) -> Track {
        let transcodings: Vec<_> = protocols
            .iter()
            .map(|protocol| json!({ "format": { "protocol": protocol } }))
            .collect();
        track_from_json(json!({
            "id": 1,
            "policy": policy,
            "media": { "transcodings": transcodings }
        }))
    }

    #[test]
    fn detects_drm_from_encrypted_only_transcodings() {
        let track =
            track_with_protocols(&["cbc-encrypted-hls", "ctr-encrypted-hls"], Some("ALLOW"));
        assert_eq!(
            soundcloud_track_restriction(&track),
            Some(TrackRestriction::Drm)
        );
    }

    #[test]
    fn encrypted_protocol_is_detected_even_with_future_variant_name() {
        let track = track_with_protocols(&["aes-encrypted-hls"], Some("ALLOW"));
        assert_eq!(
            soundcloud_track_restriction(&track),
            Some(TrackRestriction::Drm)
        );
    }

    #[test]
    fn detects_go_plus_from_block_policy_without_transcodings() {
        let track = track_from_json(json!({
            "id": 1,
            "policy": "BLOCK",
            "streamable": true,
            "media": { "transcodings": [] }
        }));
        assert_eq!(
            soundcloud_track_restriction(&track),
            Some(TrackRestriction::GoPlus)
        );
    }

    #[test]
    fn detects_go_plus_from_blocked_access_and_missing_media() {
        let track = track_from_json(json!({ "id": 1, "access": "blocked" }));
        assert_eq!(
            soundcloud_track_restriction(&track),
            Some(TrackRestriction::GoPlus)
        );
    }

    #[test]
    fn snipped_preview_is_not_restricted() {
        let track = track_from_json(json!({
            "id": 1,
            "policy": "SNIP",
            "duration": 30000,
            "full_duration": 268929,
            "media": {
                "transcodings": [
                    {
                        "snipped": true,
                        "format": { "protocol": "hls" }
                    },
                    {
                        "snipped": true,
                        "format": { "protocol": "progressive" }
                    }
                ]
            }
        }));
        assert_eq!(soundcloud_track_restriction(&track), None);
    }

    #[test]
    fn playable_track_is_not_restricted() {
        let track = track_with_protocols(&["hls"], Some("ALLOW"));
        assert_eq!(soundcloud_track_restriction(&track), None);
    }

    #[test]
    fn mixed_encrypted_and_playable_uses_playable_stream() {
        let track = track_with_protocols(&["cbc-encrypted-hls", "progressive"], Some("ALLOW"));
        assert_eq!(soundcloud_track_restriction(&track), None);
    }
}
