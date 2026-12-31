use std::fs;

use axum::http::StatusCode;
use serde_json::json;

use crate::{
    common::{
        ServerProcess, TempWorkspace,
        http::{get_json, test_client},
    },
    support::{library::write_full_library, track_ids},
};

#[tokio::test]
async fn library_delete_removes_file_updates_stats_and_clears_history() {
    let client = test_client();
    let workspace = TempWorkspace::new("library-delete");
    let music_dir = workspace.path().join("music");
    write_full_library(&music_dir);
    let server =
        ServerProcess::spawn_with_env("library-delete", &client, music_dir.clone(), Vec::new())
            .await;

    let beta_path = music_dir.join("beta.mp3");
    let beta_size = fs::metadata(&beta_path).expect("beta meta").len();
    let delete_resp = client
        .delete(server.url("/api/downloads"))
        .json(&json!([10]))
        .send()
        .await
        .expect("DELETE downloads");
    assert_eq!(delete_resp.status(), StatusCode::OK);
    assert!(!beta_path.exists(), "deleted file must be gone from disk");
    let after_delete = get_json(&client, &server.url("/api/downloads")).await;
    assert!(!track_ids(&after_delete).contains(&10));
    assert_eq!(track_ids(&after_delete).len(), 5);
    let stats = get_json(&client, &server.url("/api/downloads/stats")).await;
    assert_eq!(stats["totalTracks"], json!(5));
    assert_eq!(stats["totalDeleted"], json!(1));
    assert_eq!(stats["totalDeletedBytes"], json!(beta_size));
    let history = stats["recentDeleted"].as_array().expect("history");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0]["id"], json!(10));
    assert_eq!(history[0]["size"], json!(beta_size));
    let clear_resp = client
        .delete(server.url("/api/downloads/stats"))
        .send()
        .await
        .expect("DELETE stats");
    assert_eq!(clear_resp.status(), StatusCode::OK);
    let cleared = get_json(&client, &server.url("/api/downloads/stats")).await;
    assert!(
        cleared["recentDeleted"]
            .as_array()
            .expect("history")
            .is_empty()
    );
    assert_eq!(cleared["totalDeleted"], json!(1));
}
