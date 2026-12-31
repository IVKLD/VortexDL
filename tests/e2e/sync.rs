use std::{fs, path::Path};

use axum::http::StatusCode;
use reqwest::Client;
use serde_json::{Value, json};

use crate::{
    common::ServerProcess,
    support::{
        LIBRARY_SYNC_PASS, MockRemoteState, RAW_TOKEN, WEBDAV_PASS, WEBDAV_USER, get_json,
        sync_status,
    },
};

pub async fn check_local_backup(client: &Client, primary: &ServerProcess, fetched: &Value) {
    let local = |path: &Path| json!({ "local": { "path": path } });
    let local_json = primary.root().join("backup").join("state.json");
    let local_bad_ext = primary.root().join("backup").join("state.db");

    let status = sync_status(client, primary, "export", local(&local_bad_ext)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let traversal = Path::new("../escape.json");
    let status = sync_status(client, primary, "export", local(traversal)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let status = sync_status(client, primary, "export", local(&local_json)).await;
    assert_eq!(status, StatusCode::OK);

    let local_content: Value =
        serde_json::from_slice(&fs::read(&local_json).expect("read local snapshot"))
            .expect("parse local snapshot");
    assert_eq!(
        local_content["settings"]["webdav"]["password"],
        json!(""),
        "webdav password must be stripped on export"
    );
    assert_eq!(
        local_content["settings"]["librarySync"]["password"],
        json!(""),
        "librarySync password must be stripped on export"
    );
    assert!(
        local_content["syncedIds"]
            .as_array()
            .is_some_and(|ids| ids.contains(&json!(424242))),
        "snapshot must include synced track ids: {local_content}"
    );

    // Mutate runtime settings, then import back from local snapshot.
    let mut mutated = fetched.clone();
    mutated["system"]["limitPerPage"] = json!(99);
    client
        .post(primary.url("/api/settings"))
        .json(&mutated)
        .send()
        .await
        .expect("POST mutated settings")
        .error_for_status()
        .expect("mutated settings status");
    let status = sync_status(client, primary, "import", local(&local_json)).await;
    assert_eq!(status, StatusCode::OK);
    let after_local_import = get_json(client, &primary.url("/api/settings")).await;
    assert_eq!(
        after_local_import["system"]["limitPerPage"],
        json!(42),
        "SettingsManager in-memory state must update immediately on import"
    );
    assert_eq!(
        after_local_import["webdav"]["password"],
        json!(WEBDAV_PASS),
        "existing webdav password must be preserved on import"
    );
    assert_eq!(
        after_local_import["librarySync"]["password"],
        json!(LIBRARY_SYNC_PASS),
        "existing librarySync password must be preserved on import"
    );
}

pub async fn check_webdav_sync(
    client: &Client,
    primary: &ServerProcess,
    mock_state: &MockRemoteState,
    mock_url: &str,
) {
    let webdav = |password: &str| {
        json!({
            "webDav": {
                "baseUrl": mock_url,
                "remoteDir": "backups/vortexdl",
                "username": WEBDAV_USER,
                "password": password
            }
        })
    };
    let bad_auth = sync_status(client, primary, "export", webdav("wrong-password")).await;
    assert_eq!(bad_auth, StatusCode::UNAUTHORIZED);
    let webdav_export = sync_status(client, primary, "export", webdav(WEBDAV_PASS)).await;
    assert_eq!(webdav_export, StatusCode::OK);

    let uploaded_snapshot = {
        let guard = mock_state.inner.lock().expect("lock mock state");
        assert!(guard.created_dirs.contains("/backups"));
        assert!(guard.created_dirs.contains("/backups/vortexdl"));
        let bytes = guard
            .files
            .get("/backups/vortexdl/state.json")
            .expect("uploaded state.json")
            .clone();
        serde_json::from_slice::<Value>(&bytes).expect("parse uploaded state.json")
    };
    assert_eq!(
        uploaded_snapshot["settings"]["webdav"]["password"],
        json!("")
    );
    assert_eq!(
        uploaded_snapshot["settings"]["librarySync"]["password"],
        json!("")
    );
    // Expose same snapshot under /private/state.json for Direct URL Bearer auth test.
    {
        let mut guard = mock_state.inner.lock().expect("lock mock state");
        let bytes = guard
            .files
            .get("/backups/vortexdl/state.json")
            .expect("stored state.json")
            .clone();
        guard.files.insert("/private/state.json".to_string(), bytes);
    }

    // Fresh device imports via WebDAV -> gets settings AND keeps typed WebDAV password.
    let fresh = ServerProcess::spawn("fresh", client).await;
    let fresh_import = sync_status(client, &fresh, "import", webdav(WEBDAV_PASS)).await;
    assert_eq!(fresh_import, StatusCode::OK);
    let fresh_settings = get_json(client, &fresh.url("/api/settings")).await;
    assert_eq!(fresh_settings["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(fresh_settings["system"]["limitPerPage"], json!(42));
    assert_eq!(fresh_settings["webdav"]["password"], json!(WEBDAV_PASS));
    assert_eq!(fresh_settings["librarySync"]["username"], json!("git-user"));
    assert_eq!(
        fresh_settings["librarySync"]["password"],
        json!(""),
        "snapshot must not restore stripped librarySync password"
    );
}

pub async fn check_url_import(client: &Client, primary: &ServerProcess, mock_url: &str) {
    let raw_url = format!("{mock_url}/private/state.json");
    let provider = |token: Option<&str>| match token {
        Some(token) => json!({ "url": { "url": raw_url, "token": token } }),
        None => json!({ "url": { "url": raw_url } }),
    };
    let forbidden = sync_status(client, primary, "export", provider(None)).await;
    assert_eq!(forbidden, StatusCode::METHOD_NOT_ALLOWED);
    let no_token = sync_status(client, primary, "import", provider(None)).await;
    assert_eq!(no_token, StatusCode::UNAUTHORIZED);
    let wrong_token = sync_status(client, primary, "import", provider(Some("bad-token"))).await;
    assert_eq!(wrong_token, StatusCode::UNAUTHORIZED);

    let third = ServerProcess::spawn("raw-url", client).await;
    let import = sync_status(client, &third, "import", provider(Some(RAW_TOKEN))).await;
    assert_eq!(import, StatusCode::OK);
    let third_settings = get_json(client, &third.url("/api/settings")).await;
    assert_eq!(third_settings["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(third_settings["system"]["limitPerPage"], json!(42));
    assert_eq!(third_settings["webdav"]["password"], json!(""));
    assert_eq!(third_settings["librarySync"]["password"], json!(""));
}
