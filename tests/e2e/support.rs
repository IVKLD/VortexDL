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

use crate::common::ServerProcess;

pub const WEBDAV_USER: &str = "tester";
pub const WEBDAV_PASS: &str = "secret-pass";
pub const LIBRARY_SYNC_PASS: &str = "git-secret-pass";
pub const RAW_TOKEN: &str = "forgejo-pat-12345";

pub fn test_client() -> Client {
    Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("build reqwest client")
}

pub async fn sync_status(
    client: &Client,
    server: &ServerProcess,
    action: &str,
    provider: Value,
) -> StatusCode {
    client
        .post(server.url("/api/settings/sync"))
        .json(&json!({ "action": action, "provider": provider }))
        .send()
        .await
        .expect("POST /api/settings/sync")
        .status()
}

pub async fn get_raw(client: &Client, url: &str, range: Option<&str>) -> reqwest::Response {
    let mut request = client.get(url);
    if let Some(range) = range {
        request = request.header("Range", range);
    }
    request
        .send()
        .await
        .unwrap_or_else(|e| panic!("GET {url}: {e}"))
}

pub async fn get_json(client: &Client, url: &str) -> Value {
    client
        .get(url)
        .send()
        .await
        .unwrap_or_else(|e| panic!("GET {url}: {e}"))
        .error_for_status()
        .unwrap_or_else(|e| panic!("GET {url} status: {e}"))
        .json()
        .await
        .unwrap_or_else(|e| panic!("GET {url} json: {e}"))
}

pub fn track_ids(tracks: &Value) -> Vec<i64> {
    tracks
        .as_array()
        .expect("tracks array")
        .iter()
        .map(|track| track["id"].as_i64().expect("track id"))
        .collect()
}

pub async fn reindex(client: &Client, server: &ServerProcess) {
    let status = client
        .post(server.url("/api/library/reindex"))
        .send()
        .await
        .expect("POST reindex")
        .status();
    assert_eq!(status, StatusCode::OK);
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

pub async fn check_devices_response(resp: reqwest::Response) {
    match resp.status() {
        StatusCode::OK => {
            let devices: Vec<String> = resp.json().await.expect("devices json");
            assert!(devices.iter().all(|id| !id.is_empty()));
        }
        StatusCode::SERVICE_UNAVAILABLE => {
            let err: Value = resp.json().await.expect("devices error json");
            assert_eq!(err["code"], "DEVICE_ERROR");
            assert!(
                err["error"].as_str().is_some_and(|m| !m.is_empty()),
                "unclear devices error: {err}"
            );
        }
        status => panic!("unexpected GET /api/devices status: {status}"),
    }
}

pub async fn assert_device_conflict(resp: reqwest::Response, expected_parts: &[&str]) {
    let status = resp.status();
    let err: Value = resp.json().await.expect("device error json");
    if status == StatusCode::SERVICE_UNAVAILABLE {
        assert_eq!(err["code"], "DEVICE_ERROR");
        assert!(
            err["error"].as_str().is_some_and(|m| !m.is_empty()),
            "unclear device error: {err}"
        );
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
