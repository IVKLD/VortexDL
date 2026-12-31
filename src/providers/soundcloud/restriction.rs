use soundcloud_rs::Track;

use crate::{
    domain::TrackRestriction, providers::soundcloud::protocols::summarize_track_protocols,
};

const POLICY_BLOCK: &str = "BLOCK";
const ACCESS_BLOCKED: &str = "blocked";

/// Classifies SoundCloud playback restrictions from an already-fetched track.
///
/// Search and playlist responses include `policy`, `access` and
/// `media.transcodings`, so no extra per-track requests are needed.
/// Snipped previews (`policy: SNIP`, `snipped: true`) stay playable and are not
/// classified as restricted.
pub fn soundcloud_track_restriction(track: &Track) -> Option<TrackRestriction> {
    let protocols = summarize_track_protocols(track);

    if protocols.has_encrypted && !protocols.has_playable {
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
    use serde_json::{Value, json};
    use soundcloud_rs::Track;

    use super::soundcloud_track_restriction;
    use crate::domain::TrackRestriction;

    #[test]
    fn classifies_track_restrictions() {
        let cases: [(&str, Value, Option<TrackRestriction>); 7] = [
            (
                "encrypted only transcodings",
                json!({
                    "id": 1,
                    "policy": "ALLOW",
                    "media": { "transcodings": [
                        { "format": { "protocol": "cbc-encrypted-hls" } },
                        { "format": { "protocol": "ctr-encrypted-hls" } }
                    ] }
                }),
                Some(TrackRestriction::Drm),
            ),
            (
                "future encrypted variant name",
                json!({
                    "id": 1,
                    "policy": "ALLOW",
                    "media": { "transcodings": [
                        { "format": { "protocol": "aes-encrypted-hls" } }
                    ] }
                }),
                Some(TrackRestriction::Drm),
            ),
            (
                "block policy without transcodings",
                json!({
                    "id": 1,
                    "policy": "BLOCK",
                    "streamable": true,
                    "media": { "transcodings": [] }
                }),
                Some(TrackRestriction::GoPlus),
            ),
            (
                "blocked access with missing media",
                json!({ "id": 1, "access": "blocked" }),
                Some(TrackRestriction::GoPlus),
            ),
            (
                "snipped preview",
                json!({
                    "id": 1,
                    "policy": "SNIP",
                    "duration": 30000,
                    "full_duration": 268929,
                    "media": { "transcodings": [
                        { "snipped": true, "format": { "protocol": "hls" } },
                        { "snipped": true, "format": { "protocol": "progressive" } }
                    ] }
                }),
                None,
            ),
            (
                "playable track",
                json!({
                    "id": 1,
                    "policy": "ALLOW",
                    "media": { "transcodings": [
                        { "format": { "protocol": "hls" } }
                    ] }
                }),
                None,
            ),
            (
                "mixed encrypted and playable",
                json!({
                    "id": 1,
                    "policy": "ALLOW",
                    "media": { "transcodings": [
                        { "format": { "protocol": "cbc-encrypted-hls" } },
                        { "format": { "protocol": "progressive" } }
                    ] }
                }),
                None,
            ),
        ];

        for (name, payload, expected) in cases {
            let track: Track = serde_json::from_value(payload).expect("valid soundcloud track");
            assert_eq!(soundcloud_track_restriction(&track), expected, "{name}");
        }
    }
}
