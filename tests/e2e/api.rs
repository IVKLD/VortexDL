use axum::http::{
    StatusCode,
    header::{CACHE_CONTROL, EXPIRES, PRAGMA},
};
use reqwest::Client;
use serde_json::{Value, json};

use crate::common::ServerProcess;

pub async fn check_openapi_and_swagger(client: &Client, primary: &ServerProcess) {
    let openapi: Value = client
        .get(primary.url("/api-docs/openapi.json"))
        .send()
        .await
        .expect("GET openapi.json")
        .error_for_status()
        .expect("openapi status")
        .json()
        .await
        .expect("openapi json");
    let paths = openapi["paths"].as_object().expect("openapi paths object");
    for expected in [
        "/api/settings",
        "/api/settings/sync",
        "/api/settings/sync/snapshot",
        "/api/download/direct",
        "/api/download/player",
        "/api/devices/sync",
        "/api/devices/{device_id}/pull",
        "/api/library/reindex",
        "/api/downloads",
        "/api/downloads/stats",
        "/api/search/tracks",
        "/api/search/playlists",
        "/api/playlists/resolve",
        "/api/stream/{id}",
        "/api/stream/{id}/probe",
        "/api/stream/{id}/waveform",
    ] {
        assert!(
            paths.contains_key(expected),
            "missing OpenAPI path {expected}"
        );
    }
    let stream_responses = paths["/api/stream/{id}"]["get"]["responses"]
        .as_object()
        .expect("stream responses");
    assert!(
        stream_responses.contains_key("422"),
        "stream endpoint must document 422 DRM response"
    );
    let probe_responses = paths["/api/stream/{id}/probe"]["get"]["responses"]
        .as_object()
        .expect("probe responses");
    assert!(probe_responses.contains_key("204"));
    assert!(probe_responses.contains_key("422"));

    let swagger_resp = client
        .get(primary.url("/swagger-ui/"))
        .send()
        .await
        .expect("GET swagger-ui");
    assert!(swagger_resp.status().is_success(), "swagger-ui failed");

    // Both static frontend and API must never be cached by the browser.
    for path in ["/", "/api/settings"] {
        let resp = client
            .get(primary.url(path))
            .send()
            .await
            .unwrap_or_else(|e| panic!("GET {path}: {e}"));
        assert!(
            resp.status().is_success(),
            "GET {path} failed: {}",
            resp.status()
        );
        let headers = resp.headers();
        assert_eq!(
            headers.get(CACHE_CONTROL).and_then(|v| v.to_str().ok()),
            Some("no-store, no-cache, must-revalidate, max-age=0"),
            "missing no-store Cache-Control on {path}"
        );
        assert_eq!(
            headers.get(PRAGMA).and_then(|v| v.to_str().ok()),
            Some("no-cache"),
            "missing Pragma: no-cache on {path}"
        );
        assert_eq!(
            headers.get(EXPIRES).and_then(|v| v.to_str().ok()),
            Some("0"),
            "missing Expires: 0 on {path}"
        );
    }
}

pub async fn check_download_search_stream(client: &Client, primary: &ServerProcess) {
    let queue: Value = client
        .get(primary.url("/api/download/queue"))
        .send()
        .await
        .expect("GET queue")
        .error_for_status()
        .expect("queue status")
        .json()
        .await
        .expect("queue json");
    assert_eq!(queue, json!([]), "fresh download queue must be empty");
    let syncing: Value = client
        .get(primary.url("/api/download/syncing"))
        .send()
        .await
        .expect("GET syncing")
        .error_for_status()
        .expect("syncing status")
        .json()
        .await
        .expect("syncing json");
    assert_eq!(syncing, json!([]), "fresh syncing list must be empty");

    let direct_invalid = client
        .get(primary.url("/api/download/direct?url=https://example.com/not-supported"))
        .send()
        .await
        .expect("GET direct invalid")
        .status();
    assert_eq!(direct_invalid, StatusCode::BAD_REQUEST);
    let search_empty = client
        .get(primary.url("/api/search/tracks?query="))
        .send()
        .await
        .expect("GET search empty")
        .status();
    assert_eq!(search_empty, StatusCode::BAD_REQUEST);
    let playlist_search_empty = client
        .get(primary.url("/api/search/playlists?query="))
        .send()
        .await
        .expect("GET playlist search empty")
        .status();
    assert_eq!(playlist_search_empty, StatusCode::BAD_REQUEST);
    let playlist_resolve_invalid = client
        .post(primary.url("/api/playlists/resolve"))
        .json(&json!({ "url": "https://example.com/not-music" }))
        .send()
        .await
        .expect("POST playlist resolve invalid")
        .status();
    assert_eq!(playlist_resolve_invalid, StatusCode::BAD_REQUEST);

    let stream_missing = client
        .get(primary.url("/api/stream/999999"))
        .send()
        .await
        .expect("GET stream missing");
    assert_eq!(stream_missing.status(), StatusCode::BAD_REQUEST);
    let stream_missing_json: Value = stream_missing
        .json()
        .await
        .expect("stream missing error json");
    assert!(
        stream_missing_json["error"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    assert_eq!(stream_missing_json["code"], "BAD_REQUEST");

    let waveform_missing = client
        .get(primary.url("/api/stream/999999/waveform"))
        .send()
        .await
        .expect("GET waveform missing")
        .status();
    assert_eq!(waveform_missing, StatusCode::NOT_FOUND);
    let probe_local = client
        .get(primary.url("/api/stream/424242/probe"))
        .send()
        .await
        .expect("GET probe local");
    assert_eq!(probe_local.status(), StatusCode::NO_CONTENT);
    let probe_missing = client
        .get(primary.url("/api/stream/999999/probe"))
        .send()
        .await
        .expect("GET probe missing");
    assert_eq!(probe_missing.status(), StatusCode::BAD_REQUEST);
    let probe_missing_json: Value = probe_missing
        .json()
        .await
        .expect("probe missing error json");
    assert!(
        probe_missing_json["error"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    assert_eq!(probe_missing_json["code"], "BAD_REQUEST");
}

pub async fn check_devices(client: &Client, primary: &ServerProcess) {
    let devices_resp = client
        .get(primary.url("/api/devices"))
        .send()
        .await
        .expect("GET devices");
    assert!(devices_resp.status().is_success());
    let pull_missing = client
        .post(primary.url("/api/devices/nonexistent-device/pull"))
        .json(&json!({ "mirror": false }))
        .send()
        .await
        .expect("POST pull missing device")
        .status();
    assert!(
        pull_missing.is_client_error() || pull_missing.is_server_error(),
        "unexpected pull status: {pull_missing}"
    );
    check_no_player_errors(client, primary).await;
}

async fn check_no_player_errors(client: &Client, primary: &ServerProcess) {
    let sync_resp = client
        .post(primary.url("/api/devices/sync"))
        .send()
        .await
        .expect("POST devices sync");
    assert_eq!(sync_resp.status(), StatusCode::CONFLICT);
    let sync_json: Value = sync_resp.json().await.expect("sync error json");
    assert_eq!(sync_json["code"], "CONFLICT");
    assert!(
        sync_json["error"]
            .as_str()
            .is_some_and(|m| m.contains("player") && m.contains("connected")),
        "unclear sync error: {sync_json}"
    );

    let player_resp = client
        .post(primary.url("/api/download/player"))
        .json(&json!({ "url": "https://soundcloud.com/artist/track" }))
        .send()
        .await
        .expect("POST download player");
    assert_eq!(player_resp.status(), StatusCode::CONFLICT);
    let player_json: Value = player_resp.json().await.expect("player error json");
    assert_eq!(player_json["code"], "CONFLICT");
    assert!(
        player_json["error"]
            .as_str()
            .is_some_and(|m| m.contains("No configured and enabled ADB player")),
        "unclear player error: {player_json}"
    );
}
