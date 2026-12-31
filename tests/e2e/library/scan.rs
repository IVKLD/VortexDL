use std::fs;

use serde_json::{Value, json};

use crate::{
    common::{
        ServerProcess, TempWorkspace,
        http::{get_json, test_client},
    },
    support::{find_track, library::write_full_library, track_ids},
};

#[tokio::test]
async fn library_scan_sorts_paginates_and_reports_stats() {
    let client = test_client();
    let workspace = TempWorkspace::new("library-scan");
    let music_dir = workspace.path().join("music");
    write_full_library(&music_dir);
    let server =
        ServerProcess::spawn_with_env("library-scan", &client, music_dir.clone(), Vec::new()).await;

    // Case-insensitive name sorting with id tie-break, paging and reverse order.
    let asc = get_json(&client, &server.url("/api/downloads?sort=name&order=asc")).await;
    let asc_ids = track_ids(&asc);
    assert_eq!(asc_ids.len(), 6, "tracks: {asc}");
    assert_eq!(&asc_ids[..4], &[3, 7, 10, 2], "name + id tie-break");
    let loose = find_track(&asc, "title", &json!("loose"), "untagged track");
    let loose_id = loose["id"].as_i64().expect("loose id");
    assert!(loose_id < 0);
    assert_eq!(loose["artist"], json!("Unknown"));
    assert_eq!(loose["format"], json!("mp3"));
    assert_eq!(loose["archived"], json!(false));
    assert_eq!(
        loose["size"],
        json!(
            fs::metadata(music_dir.join("loose.mp3"))
                .expect("loose meta")
                .len()
        )
    );
    assert_eq!(&asc_ids[4..], &[loose_id, 55]);
    let limited = get_json(
        &client,
        &server.url("/api/downloads?sort=name&order=asc&limit=2"),
    )
    .await;
    assert_eq!(track_ids(&limited), vec![3, 7]);
    let desc = get_json(&client, &server.url("/api/downloads?sort=name&order=desc")).await;
    let mut expected_desc = asc_ids.clone();
    expected_desc.reverse();
    assert_eq!(track_ids(&desc), expected_desc);
    // Active track wins over archived duplicate with the same id.
    let duplicates: Vec<&Value> = asc
        .as_array()
        .expect("array")
        .iter()
        .filter(|track| track["id"] == json!(55))
        .collect();
    assert_eq!(duplicates.len(), 1, "duplicate id must collapse");
    assert_eq!(duplicates[0]["archived"], json!(false));
    assert_eq!(duplicates[0]["title"], json!("zz Active"));
    let stats = get_json(&client, &server.url("/api/downloads/stats")).await;
    let active_names = [
        "beta.mp3",
        "alpha-lower.mp3",
        "alpha-upper.mp3",
        "gamma.mp3",
        "active.mp3",
        "loose.mp3",
    ];
    let expected_size: u64 = active_names
        .iter()
        .map(|name| {
            fs::metadata(music_dir.join(name))
                .expect("active track meta")
                .len()
        })
        .sum();
    assert_eq!(stats["totalTracks"], json!(6));
    assert_eq!(stats["totalSize"], json!(expected_size));
    assert_eq!(stats["totalDeleted"], json!(0));
    assert_eq!(stats["totalDeletedBytes"], json!(0));
    assert!(
        stats["recentDeleted"]
            .as_array()
            .expect("recentDeleted array")
            .is_empty()
    );
    assert!(stats["totalDownloaded"].as_u64().expect("totalDownloaded") >= 6);
}
