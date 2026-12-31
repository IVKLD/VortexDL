use super::is_retryable_stream_error;
use crate::{
    providers::ProviderError,
    stream::{ByteRange, error::StreamError},
};

#[test]
fn retries_only_expired_stream_errors() {
    assert!(is_retryable_stream_error(&StreamError::Provider(
        ProviderError::SoundCloud(soundcloud_rs::Error::HlsStreamExpired)
    )));

    for err in [
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::DrmProtected,
        )),
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::UnsupportedHlsEncryption("AES-128".into()),
        )),
        StreamError::Provider(ProviderError::DrmProtected),
        StreamError::Provider(ProviderError::UnsupportedStream("unknown".into())),
        StreamError::Provider(ProviderError::UnsupportedHlsEncryption("AES-128".into())),
        StreamError::Provider(ProviderError::UpstreamStatus(403)),
        StreamError::Provider(ProviderError::UnsupportedPlatform(
            "https://example.com".into(),
        )),
        StreamError::TrackNotFound(1),
        StreamError::UnsupportedPlatform(2),
    ] {
        assert!(
            !is_retryable_stream_error(&err),
            "error must not trigger re-resolution: {err:?}"
        );
    }
}

#[test]
fn parses_byte_ranges() {
    assert_eq!(ByteRange::parse(None, 100), ByteRange::Full);
    assert_eq!(ByteRange::parse(Some("items=0-1"), 100), ByteRange::Full);
    assert_eq!(
        ByteRange::parse(Some("bytes=0-1,4-5"), 100),
        ByteRange::Full
    );
    assert_eq!(
        ByteRange::parse(Some("bytes=10-19"), 100),
        ByteRange::Partial(10, 19)
    );
    assert_eq!(
        ByteRange::parse(Some("bytes=90-"), 100),
        ByteRange::Partial(90, 99)
    );
    assert_eq!(
        ByteRange::parse(Some("bytes=-10"), 100),
        ByteRange::Partial(90, 99)
    );
    assert_eq!(
        ByteRange::parse(Some("bytes=-500"), 100),
        ByteRange::Partial(0, 99)
    );
    assert_eq!(
        ByteRange::parse(Some("bytes=90-500"), 100),
        ByteRange::Partial(90, 99)
    );
    for (header, total) in [
        ("bytes=50-10", 100),
        ("bytes=100-", 100),
        ("bytes=0-", 0),
        ("bytes=-0", 100),
        ("bytes=x-y", 100),
    ] {
        assert_eq!(
            ByteRange::parse(Some(header), total),
            ByteRange::Unsatisfiable,
            "{header}"
        );
    }
}
