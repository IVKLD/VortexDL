use axum::{
    body::to_bytes,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::Value;

use super::{ApiError, ErrorCode};
use crate::{devices::DeviceError, library::sync::LibrarySyncError, providers::ProviderError};

async fn response_json(response: Response) -> Value {
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body bytes");
    serde_json::from_slice(&body).expect("json body")
}

#[test]
fn maps_errors_to_status_message_and_serialized_code() {
    let cases: [(&str, ApiError, StatusCode, ErrorCode, &str, &str); 9] = [
        (
            "provider drm",
            ProviderError::DrmProtected.into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::DrmProtected,
            "\"DRM_PROTECTED\"",
            "Track is DRM-protected and cannot be played",
        ),
        (
            "soundcloud drm",
            soundcloud_rs::Error::DrmProtected.into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::DrmProtected,
            "\"DRM_PROTECTED\"",
            "Track is DRM-protected and cannot be played",
        ),
        (
            "soundcloud unsupported encryption",
            soundcloud_rs::Error::UnsupportedHlsEncryption("AES-128".into()).into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::UnsupportedEncryption,
            "\"UNSUPPORTED_ENCRYPTION\"",
            "Unsupported HLS encryption method: AES-128",
        ),
        (
            "upstream zero status",
            ProviderError::SoundCloud(soundcloud_rs::Error::UpstreamStatus(0)).into(),
            StatusCode::BAD_GATEWAY,
            ErrorCode::NetworkError,
            "\"NETWORK_ERROR\"",
            "Upstream returned HTTP 0",
        ),
        (
            "upstream forbidden",
            ProviderError::SoundCloud(soundcloud_rs::Error::UpstreamStatus(403)).into(),
            StatusCode::FORBIDDEN,
            ErrorCode::NetworkError,
            "\"NETWORK_ERROR\"",
            "Upstream returned HTTP 403",
        ),
        (
            "unsupported stream",
            ProviderError::UnsupportedStream("dash".to_string()).into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::UnsupportedStream,
            "\"UNSUPPORTED_STREAM\"",
            "Unsupported stream: dash",
        ),
        (
            "unsupported encryption",
            ProviderError::UnsupportedHlsEncryption("AES-128".to_string()).into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::UnsupportedEncryption,
            "\"UNSUPPORTED_ENCRYPTION\"",
            "Unsupported HLS encryption method: AES-128",
        ),
        (
            "sync conflict",
            DeviceError::SyncConflicts {
                device_id: "player".to_string(),
                conflicts: 2,
            }
            .into(),
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::DeviceError,
            "\"DEVICE_ERROR\"",
            "Library synchronization failed: Library sync with player has 2 unresolved conflict(s)",
        ),
        (
            "no connected player",
            LibrarySyncError::Device(DeviceError::NoConnectedPlayer).into(),
            StatusCode::CONFLICT,
            ErrorCode::Conflict,
            "\"CONFLICT\"",
            "No configured and enabled ADB player is connected. Connect a player and enable it in Settings → ADB.",
        ),
    ];

    for (name, err, status, code, code_json, message) in cases {
        assert_eq!(err.status, status, "{name}");
        assert_eq!(err.code, code, "{name}");
        assert_eq!(err.message, message, "{name}");
        assert_eq!(
            serde_json::to_string(&err.code).expect("code json"),
            code_json,
            "{name}"
        );
    }
}

#[tokio::test]
async fn provider_error_responses_contain_json_error_and_code() {
    let cases = [
        (
            ProviderError::UnsupportedHlsEncryption("AES-128".to_string()),
            "UNSUPPORTED_ENCRYPTION",
            "AES-128",
        ),
        (
            ProviderError::DrmProtected,
            "DRM_PROTECTED",
            "DRM-protected",
        ),
    ];

    for (error, expected_code, message_fragment) in cases {
        let response = error.into_response();
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{expected_code}"
        );

        let json = response_json(response).await;
        assert_eq!(json["code"], expected_code);
        assert!(
            json["error"]
                .as_str()
                .is_some_and(|message| message.contains(message_fragment)),
            "{expected_code}"
        );
    }
}
