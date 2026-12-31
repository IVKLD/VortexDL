use std::fs;

use serde_json::json;

use crate::{
    common::{
        ServerProcess, TempWorkspace,
        http::{get_json, get_raw, test_client},
        tracks::write_artist_track,
    },
    support::{find_track, library::write_full_library, track_ids},
};

#[tokio::test]
async fn library_reindex_picks_up_disk_changes() {
    let client = test_client();
    let workspace = TempWorkspace::new("library-reindex");
    let music_dir = workspace.path().join("music");
    write_full_library(&music_dir);
    let server =
        ServerProcess::spawn_with_env("library-reindex", &client, music_dir.clone(), Vec::new())
            .await;

    // Disk changes are picked up by manual reindex without restarting.
    let late_path = music_dir.join("late.mp3");
    write_artist_track(&late_path, 77, "late", b"late-audio");
    server.reindex(&client).await;
    let with_new = get_json(&client, &server.url("/api/downloads?sort=name&order=asc")).await;
    assert_eq!(track_ids(&with_new).len(), 7);
    let added = find_track(&with_new, "id", &json!(77), "added track");
    assert_eq!(added["title"], json!("late"));
    assert_eq!(
        added["size"],
        json!(fs::metadata(&late_path).expect("late meta").len())
    );
    let stats = get_json(&client, &server.url("/api/downloads/stats")).await;
    assert_eq!(stats["totalTracks"], json!(7));
    write_artist_track(
        &late_path,
        77,
        "Late Renamed",
        b"late-audio-updated-content-longer",
    );
    server.reindex(&client).await;
    let updated = get_json(&client, &server.url("/api/downloads")).await;
    let modified = find_track(&updated, "id", &json!(77), "modified track");
    assert_eq!(modified["title"], json!("Late Renamed"));
    let updated_size = fs::metadata(&late_path).expect("updated meta").len();
    assert_eq!(modified["size"], json!(updated_size));
    let updated_stream = get_raw(&client, &server.url("/api/stream/77"), None).await;
    let updated_body = updated_stream.bytes().await.expect("updated body");
    assert_eq!(
        updated_body.as_ref(),
        fs::read(&late_path).expect("read updated file").as_slice()
    );
    fs::remove_file(&late_path).expect("remove late file");
    server.reindex(&client).await;
    let after_remove = get_json(&client, &server.url("/api/downloads")).await;
    assert!(
        !track_ids(&after_remove).contains(&77),
        "stale track after disk removal: {after_remove}"
    );
    assert_eq!(track_ids(&after_remove).len(), 6);
}
