mod api;
#[path = "../common/mod.rs"]
mod common;
mod library;
mod support;
mod sync;

use axum::http::StatusCode;
use common::{ServerProcess, write_track};
use reqwest::Client;
use serde_json::{Value, json};
use support::{
    LIBRARY_SYNC_PASS, MockRemoteState, WEBDAV_PASS, WEBDAV_USER, start_mock_remote, test_client,
};

async fn reindex(client: &Client, server: &ServerProcess) {
    let status = client
        .post(server.url("/api/library/reindex"))
        .send()
        .await
        .expect("POST reindex")
        .status();
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn settings_backup_and_persistence_flow() {
    let client = test_client();
    let mock_state = MockRemoteState::default();
    let mock_url = start_mock_remote(mock_state.clone()).await;

    let mut primary = ServerProcess::spawn("settings-flow", &client).await;
    write_track(
        &primary.music_dir().join("probe-track.mp3"),
        424242,
        "Probe Artist",
        "Probe Track",
        b"probe-audio-bytes",
    );
    reindex(&client, &primary).await;

    let fetched = check_settings_crud(&client, &primary, &mock_url).await;
    check_snapshot_metadata(&client, &primary, 1).await;
    sync::check_local_backup(&client, &primary, &fetched).await;
    sync::check_webdav_sync(&client, &primary, &mock_state, &mock_url).await;
    sync::check_url_import(&client, &primary, &mock_url).await;

    // Restarting the binary on the same workspace must reload persisted settings
    // and re-index the local library from disk/cache.
    primary.restart(&client).await;
    let persisted: Value = client
        .get(primary.url("/api/settings"))
        .send()
        .await
        .expect("GET settings after restart")
        .error_for_status()
        .expect("settings after restart status")
        .json()
        .await
        .expect("settings after restart json");
    assert_eq!(
        persisted["downloads"]["namingTemplate"],
        json!("{title} - {artist}")
    );
    assert_eq!(persisted["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(persisted["system"]["limitPerPage"], json!(42));
    assert_eq!(persisted["webdav"]["baseUrl"], json!(mock_url));
    assert_eq!(persisted["webdav"]["password"], json!(WEBDAV_PASS));
    assert_eq!(persisted["librarySync"]["username"], json!("git-user"));
    assert_eq!(
        persisted["librarySync"]["password"],
        json!(LIBRARY_SYNC_PASS)
    );

    let tracks: Value = client
        .get(primary.url("/api/downloads"))
        .send()
        .await
        .expect("GET tracks after restart")
        .error_for_status()
        .expect("tracks after restart status")
        .json()
        .await
        .expect("tracks after restart json");
    let list = tracks.as_array().expect("tracks array after restart");
    assert!(
        list.iter()
            .any(|track| track["id"] == json!(424242) && track["title"] == json!("Probe Track")),
        "library must be reindexed after restart: {tracks}"
    );
}

#[tokio::test]
async fn api_contract_search_queue_devices_flow() {
    let client = test_client();
    let primary = ServerProcess::spawn("api-contract", &client).await;
    write_track(
        &primary.music_dir().join("probe-track.mp3"),
        424242,
        "Probe Artist",
        "Probe Track",
        b"probe-audio-bytes",
    );
    reindex(&client, &primary).await;

    api::check_openapi_and_swagger(&client, &primary).await;
    api::check_download_search_stream(&client, &primary).await;
    api::check_devices(&client, &primary).await;
}

async fn check_settings_crud(client: &Client, primary: &ServerProcess, mock_url: &str) -> Value {
    let initial: Value = client
        .get(primary.url("/api/settings"))
        .send()
        .await
        .expect("GET initial settings")
        .error_for_status()
        .expect("initial settings status")
        .json()
        .await
        .expect("initial settings json");
    let mut updated = initial.clone();
    updated["downloads"]["namingTemplate"] = json!("{title} - {artist}");
    updated["downloads"]["maxConcurrent"] = json!(7);
    updated["system"]["limitPerPage"] = json!(42);
    updated["webdav"]["baseUrl"] = json!(mock_url);
    updated["webdav"]["remoteDir"] = json!("backups/vortexdl");
    updated["webdav"]["username"] = json!(WEBDAV_USER);
    updated["webdav"]["password"] = json!(WEBDAV_PASS);
    updated["librarySync"]["remoteUrl"] = json!("https://git.example.invalid/music.git");
    updated["librarySync"]["username"] = json!("git-user");
    updated["librarySync"]["password"] = json!(LIBRARY_SYNC_PASS);

    let post_status = client
        .post(primary.url("/api/settings"))
        .json(&updated)
        .send()
        .await
        .expect("POST settings")
        .status();
    assert_eq!(post_status, StatusCode::OK);

    let fetched: Value = client
        .get(primary.url("/api/settings"))
        .send()
        .await
        .expect("GET updated settings")
        .error_for_status()
        .expect("updated settings status")
        .json()
        .await
        .expect("updated settings json");
    assert_eq!(fetched["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(fetched["system"]["limitPerPage"], json!(42));
    assert_eq!(fetched["webdav"]["password"], json!(WEBDAV_PASS));
    assert_eq!(fetched["librarySync"]["username"], json!("git-user"));
    assert_eq!(fetched["librarySync"]["password"], json!(LIBRARY_SYNC_PASS));
    fetched
}

async fn check_snapshot_metadata(client: &Client, primary: &ServerProcess, expected: usize) {
    let snapshot_meta: Value = client
        .get(primary.url("/api/settings/sync/snapshot"))
        .send()
        .await
        .expect("GET snapshot metadata")
        .error_for_status()
        .expect("snapshot status")
        .json()
        .await
        .expect("snapshot json");
    assert_eq!(snapshot_meta["syncRecordsCount"], json!(expected));
}
