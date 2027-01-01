use super::is_retryable_stream_error;
use crate::{providers::ProviderError, stream::error::StreamError};

#[test]
fn retries_expired_or_unauthorized_stream_errors() {
    for err in [
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::HlsStreamExpired,
        )),
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::UpstreamStatus(401),
        )),
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::UpstreamStatus(403),
        )),
    ] {
        assert!(
            is_retryable_stream_error(&err),
            "error must trigger re-resolution: {err:?}"
        );
    }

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
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::UpstreamStatus(404),
        )),
        StreamError::Provider(ProviderError::SoundCloud(
            soundcloud_rs::Error::UpstreamStatus(500),
        )),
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
