use soundcloud_rs::{PRESET_ABR_SQ, StreamType, Track, Transcoding};

pub(super) fn track_transcodings(track: &Track) -> &[Transcoding] {
    track
        .media
        .as_ref()
        .and_then(|media| media.transcodings.as_deref())
        .unwrap_or(&[])
}

fn transcoding_protocol(transcoding: &Transcoding) -> Option<&StreamType> {
    transcoding
        .format
        .as_ref()
        .and_then(|format| format.protocol.as_ref())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TrackProtocolSummary {
    pub has_playable: bool,
    pub has_encrypted: bool,
}

pub(super) fn summarize_track_protocols(track: &Track) -> TrackProtocolSummary {
    let mut summary = TrackProtocolSummary {
        has_playable: false,
        has_encrypted: false,
    };
    for transcoding in track_transcodings(track) {
        let Some(protocol) = transcoding_protocol(transcoding) else {
            continue;
        };
        if protocol.is_playable() {
            summary.has_playable = true;
            continue;
        }
        if protocol.is_encrypted() {
            summary.has_encrypted = true;
        }
    }
    summary
}

pub(super) fn is_ready_playable_transcoding(transcoding: &Transcoding) -> bool {
    let playable = transcoding_protocol(transcoding).is_some_and(StreamType::is_playable);
    playable
        && transcoding.preset.as_deref() != Some(PRESET_ABR_SQ)
        && transcoding
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty())
}
