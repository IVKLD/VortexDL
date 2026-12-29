use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{
        HeaderMap, Method, StatusCode, Uri,
        header::{AUTHORIZATION, CACHE_CONTROL, EXPIRES, PRAGMA},
    },
    routing::any,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use id3::{
    Content, Tag, TagLike, Version,
    frame::{ExtendedText, Frame},
};
use reqwest::Client;
use serde_json::{Value, json};
use tokio::time::sleep;

const WEBDAV_USER: &str = "tester";
const WEBDAV_PASS: &str = "secret-pass";
const RAW_TOKEN: &str = "forgejo-pat-12345";

struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("vortexdl-{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root).expect("create temp workspace");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct ServerProcess {
    child: Child,
    base_url: String,
    _workspace: TempWorkspace,
}

impl ServerProcess {
    async fn spawn(label: &str, client: &Client) -> Self {
        let workspace = TempWorkspace::new(label);
        let config_dir = workspace.path().join("config");
        let home_dir = workspace.path().join("home");
        let music_dir = workspace.path().join("music");
        fs::create_dir_all(&config_dir).expect("create config dir");
        fs::create_dir_all(&home_dir).expect("create home dir");
        fs::create_dir_all(&music_dir).expect("create music dir");

        let port = pick_free_port();
        let child = Command::new(env!("CARGO_BIN_EXE_vortex-dl"))
            .args([
                "--serve",
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--output",
                music_dir.to_str().expect("utf8 music dir"),
            ])
            .env("XDG_CONFIG_HOME", &config_dir)
            .env("HOME", &home_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn vortex-dl binary");

        let base_url = format!("http://127.0.0.1:{port}");
        let mut server = Self {
            child,
            base_url,
            _workspace: workspace,
        };
        server.wait_ready(client).await;
        server
    }

    async fn wait_ready(&mut self, client: &Client) {
        let url = format!("{}/api/settings", self.base_url);
        for _ in 0..600 {
            if let Some(status) = self.child.try_wait().expect("check child status") {
                panic!("vortex-dl exited prematurely with {status}");
            }
            if let Ok(resp) = client.get(&url).send().await
                && resp.status().is_success()
            {
                return;
            }
            sleep(Duration::from_millis(50)).await;
        }
        panic!("vortex-dl server did not become ready at {url}");
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    fn root(&self) -> &Path {
        self._workspace.path()
    }

    fn music_dir(&self) -> PathBuf {
        self._workspace.path().join("music")
    }
}

fn write_tagged_track(path: &Path, id: i64) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create music dir");
    }
    fs::write(path, b"").expect("create audio placeholder");
    let mut tag = Tag::new();
    tag.set_title("Probe Track");
    tag.set_artist("Probe Artist");
    tag.add_frame(Frame::with_content(
        "TXXX",
        Content::ExtendedText(ExtendedText {
            description: "vortex-track-id".to_string(),
            value: id.to_string(),
        }),
    ));
    tag.add_frame(Frame::with_content(
        "TXXX",
        Content::ExtendedText(ExtendedText {
            description: "vortex-platform".to_string(),
            value: "soundcloud".to_string(),
        }),
    ));
    tag.write_to_path(path, Version::Id3v23)
        .expect("write track tags");
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open audio placeholder");
    file.write_all(b"probe-audio-bytes")
        .expect("append audio bytes");
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone, Default)]
struct MockRemoteState {
    inner: Arc<Mutex<MockRemoteInner>>,
}

#[derive(Default)]
struct MockRemoteInner {
    created_dirs: HashSet<String>,
    files: std::collections::HashMap<String, Vec<u8>>,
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

async fn start_mock_remote(state: MockRemoteState) -> String {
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

fn pick_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().expect("local addr").port()
}

#[tokio::test]
async fn comprehensive_e2e_smoke() {
    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("build reqwest client");

    let mock_state = MockRemoteState::default();
    let mock_url = start_mock_remote(mock_state.clone()).await;

    let primary = ServerProcess::spawn("primary", &client).await;
    write_tagged_track(&primary.music_dir().join("probe-track.mp3"), 424242);

    // 1. OpenAPI & Swagger UI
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

    // 2. Settings CRUD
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
        .json()
        .await
        .expect("updated settings json");
    assert_eq!(fetched["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(fetched["system"]["limitPerPage"], json!(42));
    assert_eq!(fetched["webdav"]["password"], json!(WEBDAV_PASS));

    // 3. Snapshot metadata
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
    assert_eq!(snapshot_meta["syncRecordsCount"], json!(0));

    // 4. Local Backup Export / Validation / Import
    let local_json = primary.root().join("backup").join("state.json");
    let local_bad_ext = primary.root().join("backup").join("state.db");
    let bad_ext_status = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "export",
            "provider": { "local": { "path": local_bad_ext } }
        }))
        .send()
        .await
        .expect("POST bad ext")
        .status();
    assert_eq!(bad_ext_status, StatusCode::BAD_REQUEST);

    let traversal_status = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "export",
            "provider": { "local": { "path": "../escape.json" } }
        }))
        .send()
        .await
        .expect("POST path traversal")
        .status();
    assert_eq!(traversal_status, StatusCode::BAD_REQUEST);

    let export_local_status = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "export",
            "provider": { "local": { "path": local_json } }
        }))
        .send()
        .await
        .expect("POST local export")
        .status();
    assert_eq!(export_local_status, StatusCode::OK);

    let local_content: Value =
        serde_json::from_slice(&fs::read(&local_json).expect("read local snapshot"))
            .expect("parse local snapshot");
    assert_eq!(
        local_content["settings"]["webdav"]["password"],
        json!(""),
        "password must be stripped on export"
    );

    // Mutate runtime settings, then import back from local snapshot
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

    let import_local_status = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "import",
            "provider": { "local": { "path": local_json } }
        }))
        .send()
        .await
        .expect("POST local import")
        .status();
    assert_eq!(import_local_status, StatusCode::OK);

    let after_local_import: Value = client
        .get(primary.url("/api/settings"))
        .send()
        .await
        .expect("GET settings after local import")
        .json()
        .await
        .expect("json after local import");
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

    // 5. WebDAV Export (nested remoteDir) + Auth failure + Import on fresh device
    let webdav_bad_auth = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "export",
            "provider": {
                "webDav": {
                    "baseUrl": mock_url,
                    "remoteDir": "backups/vortexdl",
                    "username": WEBDAV_USER,
                    "password": "wrong-password"
                }
            }
        }))
        .send()
        .await
        .expect("POST webdav bad auth")
        .status();
    assert_eq!(webdav_bad_auth, StatusCode::UNAUTHORIZED);

    let webdav_export = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "export",
            "provider": {
                "webDav": {
                    "baseUrl": mock_url,
                    "remoteDir": "backups/vortexdl",
                    "username": WEBDAV_USER,
                    "password": WEBDAV_PASS
                }
            }
        }))
        .send()
        .await
        .expect("POST webdav export")
        .status();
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

    // Expose same snapshot under /private/state.json for Direct URL Bearer auth test
    {
        let mut guard = mock_state.inner.lock().expect("lock mock state");
        let bytes = guard
            .files
            .get("/backups/vortexdl/state.json")
            .expect("stored state.json")
            .clone();
        guard.files.insert("/private/state.json".to_string(), bytes);
    }

    // Fresh device imports via WebDAV -> gets settings AND keeps typed WebDAV password
    let fresh = ServerProcess::spawn("fresh", &client).await;
    let fresh_import = client
        .post(fresh.url("/api/settings/sync"))
        .json(&json!({
            "action": "import",
            "provider": {
                "webDav": {
                    "baseUrl": mock_url,
                    "remoteDir": "backups/vortexdl",
                    "username": WEBDAV_USER,
                    "password": WEBDAV_PASS
                }
            }
        }))
        .send()
        .await
        .expect("POST fresh webdav import")
        .status();
    assert_eq!(fresh_import, StatusCode::OK);

    let fresh_settings: Value = client
        .get(fresh.url("/api/settings"))
        .send()
        .await
        .expect("GET fresh settings")
        .json()
        .await
        .expect("fresh settings json");
    assert_eq!(fresh_settings["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(fresh_settings["system"]["limitPerPage"], json!(42));
    assert_eq!(fresh_settings["webdav"]["password"], json!(WEBDAV_PASS));

    // 6. Direct URL (read-only + Bearer token for private repo)
    let raw_url = format!("{mock_url}/private/state.json");
    let url_export = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "export",
            "provider": { "url": { "url": raw_url } }
        }))
        .send()
        .await
        .expect("POST url export")
        .status();
    assert_eq!(url_export, StatusCode::METHOD_NOT_ALLOWED);

    let url_no_token = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "import",
            "provider": { "url": { "url": raw_url } }
        }))
        .send()
        .await
        .expect("POST url import without token")
        .status();
    assert_eq!(url_no_token, StatusCode::UNAUTHORIZED);

    let url_wrong_token = client
        .post(primary.url("/api/settings/sync"))
        .json(&json!({
            "action": "import",
            "provider": { "url": { "url": raw_url, "token": "bad-token" } }
        }))
        .send()
        .await
        .expect("POST url import wrong token")
        .status();
    assert_eq!(url_wrong_token, StatusCode::UNAUTHORIZED);

    let third = ServerProcess::spawn("raw-url", &client).await;
    let url_ok = client
        .post(third.url("/api/settings/sync"))
        .json(&json!({
            "action": "import",
            "provider": { "url": { "url": raw_url, "token": RAW_TOKEN } }
        }))
        .send()
        .await
        .expect("POST url import valid token")
        .status();
    assert_eq!(url_ok, StatusCode::OK);

    let third_settings: Value = client
        .get(third.url("/api/settings"))
        .send()
        .await
        .expect("GET third settings")
        .json()
        .await
        .expect("third settings json");
    assert_eq!(third_settings["downloads"]["maxConcurrent"], json!(7));
    assert_eq!(third_settings["system"]["limitPerPage"], json!(42));

    // 7. Library, Tracks, Stats
    let tracks: Value = client
        .get(primary.url("/api/downloads"))
        .send()
        .await
        .expect("GET tracks")
        .error_for_status()
        .expect("tracks status")
        .json()
        .await
        .expect("tracks json");
    assert!(tracks.is_array() || tracks.is_object());

    let stats_status = client
        .get(primary.url("/api/downloads/stats"))
        .send()
        .await
        .expect("GET stats")
        .status();
    assert_eq!(stats_status, StatusCode::OK);

    let clear_stats_status = client
        .delete(primary.url("/api/downloads/stats"))
        .send()
        .await
        .expect("DELETE stats")
        .status();
    assert_eq!(clear_stats_status, StatusCode::OK);

    let reindex_status = client
        .post(primary.url("/api/library/reindex"))
        .send()
        .await
        .expect("POST reindex")
        .status();
    assert_eq!(reindex_status, StatusCode::OK);

    // 8. Download queue, direct download validation, search, stream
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
    assert!(queue.as_array().is_some());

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
    assert!(syncing.as_array().is_some());

    let direct_invalid = client
        .get(primary.url("/api/download/direct?url=https://example.com/not-supported"))
        .send()
        .await
        .expect("GET direct invalid")
        .status();
    assert_eq!(direct_invalid, StatusCode::BAD_REQUEST);

    let search_empty = client
        .get(primary.url("/api/search/tracks?q="))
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
        .expect("GET stream missing")
        .status();
    assert_eq!(stream_missing, StatusCode::BAD_REQUEST);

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

    // 9. Devices endpoints (must respond cleanly without panicking)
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
}
