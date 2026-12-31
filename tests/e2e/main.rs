mod api;
#[path = "../common/mod.rs"]
mod common;
mod library;
mod support;
mod sync;

use common::{
    ServerProcess,
    http::{get_json, test_client},
    library::{PROBE_TRACK_ID, seed_probe_track},
    settings::{get_settings, update_settings},
};
use reqwest::Client;
use serde_json::{Value, json};
use support::{
    EXPECTED_LIBRARY_SYNC_USERNAME, EXPECTED_LIMIT_PER_PAGE, EXPECTED_MAX_CONCURRENT,
    LIBRARY_SYNC_PASS, MockRemoteState, WEBDAV_PASS, WEBDAV_USER, assert_expected_settings,
    start_mock_remote,
};

#[tokio::test]
async fn settings_backup_and_persistence_flow() {
    let client = test_client();
    let mock_state = MockRemoteState::default();
    let mock_url = start_mock_remote(mock_state.clone()).await;

    let mut primary = ServerProcess::spawn("settings-flow", &client).await;
    seed_probe_track(&client, &primary).await;

    let fetched = check_settings_crud(&client, &primary, &mock_url).await;
    check_snapshot_metadata(&client, &primary, 1).await;
    sync::check_local_backup(&client, &primary, &fetched).await;
    sync::check_webdav_sync(&client, &primary, &mock_state, &mock_url).await;
    sync::check_url_import(&client, &primary, &mock_url).await;

    // Restarting the binary on the same workspace must reload persisted settings
    // and re-index the local library from disk/cache.
    primary.restart(&client).await;
    let persisted = get_settings(&client, &primary).await;
    assert_expected_settings(&persisted, WEBDAV_PASS, LIBRARY_SYNC_PASS);
    assert_eq!(
        persisted["downloads"]["namingTemplate"],
        json!("{title} - {artist}")
    );
    assert_eq!(persisted["webdav"]["baseUrl"], json!(mock_url));

    let tracks = get_json(&client, &primary.url("/api/downloads")).await;
    let list = tracks.as_array().expect("tracks array after restart");
    assert!(
        list.iter()
            .any(|track| track["id"] == json!(PROBE_TRACK_ID)
                && track["title"] == json!("Probe Track")),
        "library must be reindexed after restart: {tracks}"
    );
}

#[tokio::test]
async fn api_contract_search_queue_devices_flow() {
    let client = test_client();
    let primary = ServerProcess::spawn("api-contract", &client).await;
    seed_probe_track(&client, &primary).await;

    api::check_openapi_and_swagger(&client, &primary).await;
    api::check_download_search_stream(&client, &primary).await;
    api::check_devices(&client, &primary).await;
}

async fn check_settings_crud(client: &Client, primary: &ServerProcess, mock_url: &str) -> Value {
    update_settings(client, primary, |updated| {
        updated["downloads"]["namingTemplate"] = json!("{title} - {artist}");
        updated["downloads"]["maxConcurrent"] = json!(EXPECTED_MAX_CONCURRENT);
        updated["system"]["limitPerPage"] = json!(EXPECTED_LIMIT_PER_PAGE);
        updated["webdav"]["baseUrl"] = json!(mock_url);
        updated["webdav"]["remoteDir"] = json!("backups/vortexdl");
        updated["webdav"]["username"] = json!(WEBDAV_USER);
        updated["webdav"]["password"] = json!(WEBDAV_PASS);
        updated["librarySync"]["remoteUrl"] = json!("https://git.example.invalid/music.git");
        updated["librarySync"]["username"] = json!(EXPECTED_LIBRARY_SYNC_USERNAME);
        updated["librarySync"]["password"] = json!(LIBRARY_SYNC_PASS);
    })
    .await;

    let fetched = get_settings(client, primary).await;
    assert_expected_settings(&fetched, WEBDAV_PASS, LIBRARY_SYNC_PASS);
    fetched
}

async fn check_snapshot_metadata(client: &Client, primary: &ServerProcess, expected: usize) {
    let snapshot_meta = get_json(client, &primary.url("/api/settings/sync/snapshot")).await;
    assert_eq!(snapshot_meta["syncRecordsCount"], json!(expected));
}
