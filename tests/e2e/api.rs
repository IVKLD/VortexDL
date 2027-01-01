use axum::http::{
    StatusCode,
    header::{CACHE_CONTROL, EXPIRES, PRAGMA},
};
use reqwest::Client;
use serde_json::{Value, json};

use crate::{
    common::{
        ServerProcess,
        http::{
            get_json, get_response, get_status, post_json_response, post_json_status, post_response,
        },
        library::PROBE_TRACK_ID,
    },
    support::{assert_device_conflict, assert_device_error_body},
};

pub async fn check_openapi_and_swagger(client: &Client, primary: &ServerProcess) {
    let openapi = get_json(client, &primary.url("/api-docs/openapi.json")).await;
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
        "/api/playlists/by-id",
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

    let swagger_status = get_status(client, &primary.url("/swagger-ui/")).await;
    assert!(swagger_status.is_success(), "swagger-ui failed");

    // Both static frontend and API must never be cached by the browser.
    for path in ["/", "/api/settings"] {
        let resp = get_response(client, &primary.url(path)).await;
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
    let queue = get_json(client, &primary.url("/api/download/queue")).await;
    assert_eq!(queue, json!([]), "fresh download queue must be empty");
    let syncing = get_json(client, &primary.url("/api/download/syncing")).await;
    assert_eq!(syncing, json!([]), "fresh syncing list must be empty");

    let direct_invalid = get_status(
        client,
        &primary.url("/api/download/direct?url=https://example.com/not-supported"),
    )
    .await;
    assert_eq!(direct_invalid, StatusCode::BAD_REQUEST);
    let search_empty = get_status(client, &primary.url("/api/search/tracks?query=")).await;
    assert_eq!(search_empty, StatusCode::BAD_REQUEST);
    let playlist_search_empty =
        get_status(client, &primary.url("/api/search/playlists?query=")).await;
    assert_eq!(playlist_search_empty, StatusCode::BAD_REQUEST);
    let playlist_resolve_invalid = get_status(
        client,
        &primary.url("/api/playlists/resolve?url=https%3A%2F%2Fexample.com%2Fnot-music"),
    )
    .await;
    assert_eq!(playlist_resolve_invalid, StatusCode::BAD_REQUEST);
    let playlist_unknown_platform = get_status(
        client,
        &primary.url("/api/playlists/by-id?platform=unknown&id=abc"),
    )
    .await;
    assert_eq!(playlist_unknown_platform, StatusCode::BAD_REQUEST);
    let playlist_local_platform = get_status(
        client,
        &primary.url("/api/playlists/by-id?platform=local&id=abc"),
    )
    .await;
    assert_eq!(playlist_local_platform, StatusCode::BAD_REQUEST);
    let playlist_invalid_youtube_id = get_status(
        client,
        &primary.url("/api/playlists/by-id?platform=youtube&id=not-a-playlist"),
    )
    .await;
    assert_eq!(playlist_invalid_youtube_id, StatusCode::BAD_REQUEST);
    let playlist_empty_id = get_status(
        client,
        &primary.url("/api/playlists/by-id?platform=youtube&id="),
    )
    .await;
    assert_eq!(playlist_empty_id, StatusCode::BAD_REQUEST);

    let stream_missing = get_response(client, &primary.url("/api/stream/999999")).await;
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

    let waveform_missing = get_status(client, &primary.url("/api/stream/999999/waveform")).await;
    assert_eq!(waveform_missing, StatusCode::NOT_FOUND);
    let probe_local = get_status(
        client,
        &primary.url(&format!("/api/stream/{PROBE_TRACK_ID}/probe")),
    )
    .await;
    assert_eq!(probe_local, StatusCode::NO_CONTENT);
    let probe_missing = get_response(client, &primary.url("/api/stream/999999/probe")).await;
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
    let devices_resp = get_response(client, &primary.url("/api/devices")).await;
    match devices_resp.status() {
        StatusCode::OK => {
            let devices: Vec<String> = devices_resp.json().await.expect("devices json");
            assert!(devices.iter().all(|id| !id.is_empty()));
        }
        StatusCode::SERVICE_UNAVAILABLE => {
            let err: Value = devices_resp.json().await.expect("devices error json");
            assert_device_error_body(&err);
        }
        status => panic!("unexpected GET /api/devices status: {status}"),
    }
    let pull_missing = post_json_status(
        client,
        &primary.url("/api/devices/nonexistent-device/pull"),
        &json!({ "mirror": false }),
    )
    .await;
    assert!(
        pull_missing.is_client_error() || pull_missing.is_server_error(),
        "unexpected pull status: {pull_missing}"
    );
    check_no_player_errors(client, primary).await;
}

async fn check_no_player_errors(client: &Client, primary: &ServerProcess) {
    let sync_resp = post_response(client, &primary.url("/api/devices/sync")).await;
    assert_device_conflict(sync_resp, &["player", "connected"]).await;

    let player_resp = post_json_response(
        client,
        &primary.url("/api/download/player"),
        &json!({ "url": "https://soundcloud.com/artist/track" }),
    )
    .await;
    assert_device_conflict(player_resp, &["No configured and enabled ADB player"]).await;
}
