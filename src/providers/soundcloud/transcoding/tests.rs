use serde_json::json;
use soundcloud_rs::{Media, StreamType, Track, Transcoding, TranscodingFormat};

use super::{
    PlayableKind, RawTrack, TranscodingKind, cached_track_has_playable_protocol,
    select_transcoding_candidates,
};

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
fn deserializes_raw_track_protocol_fields() {
    let payload = json!({
        "id": 42,
        "title": "ignored field",
        "media": {
            "transcodings": [
                {
                    "url": "https://api.example/1",
                    "preset": "aac_160k",
                    "snipped": false,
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
    let transcodings = track
        .media
        .as_ref()
        .and_then(|media| media.transcodings.as_ref())
        .expect("transcodings");
    let protocols: Vec<_> = transcodings
        .iter()
        .map(|transcoding| transcoding.protocol())
        .collect();

    assert_eq!(
        protocols,
        vec![
            Some("hls"),
            Some("progressive"),
            Some("cbc-encrypted-hls"),
            Some("ctr-encrypted-hls"),
            Some("dash"),
            None,
        ]
    );
    assert_eq!(
        transcodings[0].url.as_deref(),
        Some("https://api.example/1")
    );
    assert_eq!(transcodings[0].preset.as_deref(), Some("aac_160k"));
    assert_eq!(transcodings[0].snipped, Some(false));
}

type CachedTranscodingSpec = (StreamType, &'static str, bool, Option<&'static str>);
type CachedTrackCase = (&'static str, &'static [CachedTranscodingSpec], bool);

#[test]
fn cached_track_is_usable_only_with_playable_known_protocol() {
    let cases: [CachedTrackCase; 8] = [
        (
            "known hls",
            &[(StreamType::Hls, "aac_160k", false, Some("/1"))],
            true,
        ),
        (
            "mixed entries",
            &[
                (StreamType::None, "aac_160k", false, Some("/1")),
                (StreamType::Progressive, "mp3_128", false, Some("/2")),
            ],
            true,
        ),
        (
            "unknown only",
            &[(StreamType::None, "aac_160k", false, Some("/1"))],
            false,
        ),
        (
            "encrypted only",
            &[(StreamType::Encrypted, "aac_160k", false, Some("/1"))],
            false,
        ),
        (
            "snipped preview",
            &[(StreamType::Hls, "mp3_1_0", true, Some("/1"))],
            true,
        ),
        (
            "adaptive preset",
            &[(StreamType::Hls, "abr_sq", false, Some("/1"))],
            false,
        ),
        (
            "missing url",
            &[(StreamType::Hls, "aac_160k", false, None)],
            false,
        ),
        ("empty", &[], false),
    ];

    for (name, entries, expected) in cases {
        let transcodings = entries
            .iter()
            .map(|(protocol, preset, snipped, url)| {
                cached_transcoding(Some(protocol.clone()), preset, *snipped, *url)
            })
            .collect();
        let track = cached_track(transcodings);
        assert_eq!(
            cached_track_has_playable_protocol(&track),
            expected,
            "{name}"
        );
    }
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
    assert_eq!(selected, vec![PlayableKind::Progressive, PlayableKind::Hls]);
}

#[test]
fn converts_protocol_api_encrypted_transcoding_to_drm() {
    let cached = cached_track(vec![cached_transcoding(
        Some(StreamType::Encrypted),
        "aac_160k",
        false,
        Some("/1"),
    )]);
    let raw = RawTrack::from(&cached);
    assert!(matches!(
        select_transcoding_candidates(&raw),
        Err(crate::providers::ProviderError::DrmProtected)
    ));
}
