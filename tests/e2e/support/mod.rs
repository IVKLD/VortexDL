use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header::AUTHORIZATION},
    routing::any,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::Client;
use serde_json::{Value, json};

use crate::common::{ServerProcess, http::post_json_status};

pub mod library;

pub const WEBDAV_USER: &str = "tester";
pub const WEBDAV_PASS: &str = "secret-pass";
pub const LIBRARY_SYNC_PASS: &str = "git-secret-pass";
pub const RAW_TOKEN: &str = "forgejo-pat-12345";
pub const EXPECTED_MAX_CONCURRENT: i64 = 7;
pub const EXPECTED_LIMIT_PER_PAGE: i64 = 42;
pub const EXPECTED_LIBRARY_SYNC_USERNAME: &str = "git-user";

pub async fn sync_status(
    client: &Client,
    server: &ServerProcess,
    action: &str,
    provider: Value,
) -> StatusCode {
    post_json_status(
        client,
        &server.url("/api/settings/sync"),
        &json!({ "action": action, "provider": provider }),
    )
    .await
}

pub fn track_ids(tracks: &Value) -> Vec<i64> {
    tracks
        .as_array()
        .expect("tracks array")
        .iter()
        .map(|track| track["id"].as_i64().expect("track id"))
        .collect()
}

pub fn find_track<'a>(tracks: &'a Value, field: &str, value: &Value, message: &str) -> &'a Value {
    tracks
        .as_array()
        .expect("tracks array")
        .iter()
        .find(|track| &track[field] == value)
        .expect(message)
}

pub fn assert_expected_settings(
    settings: &Value,
    webdav_password: &str,
    library_sync_password: &str,
) {
    assert_eq!(
        settings["downloads"]["maxConcurrent"],
        json!(EXPECTED_MAX_CONCURRENT)
    );
    assert_eq!(
        settings["system"]["limitPerPage"],
        json!(EXPECTED_LIMIT_PER_PAGE)
    );
    assert_eq!(settings["webdav"]["password"], json!(webdav_password));
    assert_eq!(
        settings["librarySync"]["username"],
        json!(EXPECTED_LIBRARY_SYNC_USERNAME)
    );
    assert_eq!(
        settings["librarySync"]["password"],
        json!(library_sync_password)
    );
}

#[derive(Clone, Default)]
pub struct MockRemoteState {
    pub inner: Arc<Mutex<MockRemoteInner>>,
}

#[derive(Default)]
pub struct MockRemoteInner {
    pub created_dirs: HashSet<String>,
    pub files: HashMap<String, Vec<u8>>,
}

async fn mock_remote_handler(
    State(state): State<MockRemoteState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, Vec<u8>) {
    let path = uri.path().to_string();

    if path.starts_with("/private/") {
        let expected = format!("Bearer {RAW_TOKEN}");
        let auth = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok());
        if auth != Some(expected.as_str()) {
            return (StatusCode::UNAUTHORIZED, b"unauthorized".to_vec());
        }
        if method == Method::GET {
            let guard = state.inner.lock().expect("lock mock state");
            return match guard.files.get(&path) {
                Some(data) => (StatusCode::OK, data.clone()),
                None => (StatusCode::NOT_FOUND, b"not found".to_vec()),
            };
        }
        return (StatusCode::METHOD_NOT_ALLOWED, Vec::new());
    }

    let expected_basic = format!(
        "Basic {}",
        STANDARD.encode(format!("{WEBDAV_USER}:{WEBDAV_PASS}"))
    );
    let auth = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok());
    if auth != Some(expected_basic.as_str()) {
        return (StatusCode::UNAUTHORIZED, b"unauthorized".to_vec());
    }

    let mut guard = state.inner.lock().expect("lock mock state");
    match method.as_str() {
        "MKCOL" => {
            let trimmed = path.trim_end_matches('/');
            let parent = trimmed.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
            if !parent.is_empty() && !guard.created_dirs.contains(parent) {
                return (StatusCode::CONFLICT, b"parent missing".to_vec());
            }
            if guard.created_dirs.contains(trimmed) {
                return (StatusCode::METHOD_NOT_ALLOWED, Vec::new());
            }
            guard.created_dirs.insert(trimmed.to_string());
            (StatusCode::CREATED, Vec::new())
        }
        "PUT" => {
            let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
            if !parent.is_empty() && !guard.created_dirs.contains(parent) {
                return (StatusCode::CONFLICT, b"dir missing".to_vec());
            }
            guard.files.insert(path, body.to_vec());
            (StatusCode::CREATED, Vec::new())
        }
        "GET" => match guard.files.get(&path) {
            Some(data) => (StatusCode::OK, data.clone()),
            None => (StatusCode::NOT_FOUND, b"not found".to_vec()),
        },
        _ => (StatusCode::METHOD_NOT_ALLOWED, Vec::new()),
    }
}

pub async fn start_mock_remote(state: MockRemoteState) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock remote");
    let addr = listener.local_addr().expect("mock local addr");
    let app = Router::new()
        .route("/{*path}", any(mock_remote_handler))
        .with_state(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

pub fn assert_device_error_body(err: &Value) {
    assert_eq!(err["code"], "DEVICE_ERROR");
    assert!(
        err["error"].as_str().is_some_and(|m| !m.is_empty()),
        "unclear device error: {err}"
    );
}

pub async fn assert_device_conflict(resp: reqwest::Response, expected_parts: &[&str]) {
    let status = resp.status();
    let err: Value = resp.json().await.expect("device error json");
    if status == StatusCode::SERVICE_UNAVAILABLE {
        assert_device_error_body(&err);
        return;
    }
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["code"], "CONFLICT");
    assert!(
        err["error"]
            .as_str()
            .is_some_and(|m| expected_parts.iter().all(|part| m.contains(part))),
        "unclear device error: {err}"
    );
}
