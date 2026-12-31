use std::fs;

use axum::http::{
    StatusCode,
    header::{ACCEPT_RANGES, CONTENT_RANGE},
};
use serde_json::{Value, json};

use crate::{
    common::{ServerProcess, TempWorkspace, write_track},
    support::{get_json, get_raw, reindex, test_client, track_ids},
};

#[tokio::test]
async fn library_scan_stream_and_track_lifecycle_flow() {
    let client = test_client();
    let workspace = TempWorkspace::new("library-files");
    let music_dir = workspace.path().join("music");
    let put = |file: &str, id: i64, title: &str, audio: &[u8]| {
        write_track(&music_dir.join(file), id, "Artist", title, audio);
    };
    put("beta.mp3", 10, "beta", b"beta-audio");
    put(
        "alpha-lower.mp3",
        3,
        "Alpha",
        b"alpha-audio-payload-0123456789",
    );
    put("alpha-upper.mp3", 7, "ALPHA", b"upper-audio");
    put("gamma.mp3", 2, "gamma", b"gamma-audio");
    put("active.mp3", 55, "zz Active", b"active-audio-bytes");
    put(
        ".archive/archived.mp3",
        55,
        "zz Archived",
        b"archived-audio-bytes-different",
    );
    let loose_path = music_dir.join("loose.mp3");
    fs::write(&loose_path, [0u8, 1, 2, 3, 255, 17, 42]).expect("write untagged track");
    let primary =
        ServerProcess::spawn_with_env("library-flow", &client, music_dir.clone(), Vec::new()).await;

    // Case-insensitive name sorting with id tie-break, paging and reverse order.
    let asc = get_json(&client, &primary.url("/api/downloads?sort=name&order=asc")).await;
    let asc_ids = track_ids(&asc);
    assert_eq!(asc_ids.len(), 6, "tracks: {asc}");
    assert_eq!(&asc_ids[..4], &[3, 7, 10, 2], "name + id tie-break");
    let loose = asc
        .as_array()
        .expect("array")
        .iter()
        .find(|track| track["title"] == json!("loose"))
        .expect("untagged track");
    let loose_id = loose["id"].as_i64().expect("loose id");
    assert!(loose_id < 0);
    assert_eq!(loose["artist"], json!("Unknown"));
    assert_eq!(loose["format"], json!("mp3"));
    assert_eq!(loose["archived"], json!(false));
    assert_eq!(
        loose["size"],
        json!(fs::metadata(&loose_path).expect("loose meta").len())
    );
    assert_eq!(&asc_ids[4..], &[loose_id, 55]);
    let limited = get_json(
        &client,
        &primary.url("/api/downloads?sort=name&order=asc&limit=2"),
    )
    .await;
    assert_eq!(track_ids(&limited), vec![3, 7]);
    let desc = get_json(&client, &primary.url("/api/downloads?sort=name&order=desc")).await;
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
    let stats = get_json(&client, &primary.url("/api/downloads/stats")).await;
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
    // Local streaming and HTTP range semantics.
    let alpha_path = music_dir.join("alpha-lower.mp3");
    let alpha_bytes = fs::read(&alpha_path).expect("read alpha file");
    let len = alpha_bytes.len() as u64;
    let stream_url = primary.url("/api/stream/3");
    let full = get_raw(&client, &stream_url, None).await;
    assert_eq!(full.status(), StatusCode::OK);
    assert_eq!(
        full.headers()
            .get(ACCEPT_RANGES)
            .and_then(|v| v.to_str().ok()),
        Some("bytes")
    );
    assert_eq!(
        full.bytes().await.expect("full body").as_ref(),
        alpha_bytes.as_slice()
    );
    let range = get_raw(&client, &stream_url, Some("bytes=5-12")).await;
    assert_eq!(range.status(), StatusCode::PARTIAL_CONTENT);
    let expected_range = format!("bytes 5-12/{len}");
    assert_eq!(
        range
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok()),
        Some(expected_range.as_str())
    );
    assert_eq!(
        range.bytes().await.expect("range body").as_ref(),
        &alpha_bytes[5..=12]
    );
    let suffix = get_raw(&client, &stream_url, Some("bytes=-4")).await;
    assert_eq!(suffix.status(), StatusCode::PARTIAL_CONTENT);
    let suffix_start = (len - 4) as usize;
    let expected_suffix = format!("bytes {suffix_start}-{}/{len}", len - 1);
    assert_eq!(
        suffix
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok()),
        Some(expected_suffix.as_str())
    );
    assert_eq!(
        suffix.bytes().await.expect("suffix body").as_ref(),
        &alpha_bytes[suffix_start..]
    );
    let unsatisfiable_range = format!("bytes={len}-");
    let unsatisfiable = get_raw(&client, &stream_url, Some(&unsatisfiable_range)).await;
    assert_eq!(unsatisfiable.status(), StatusCode::RANGE_NOT_SATISFIABLE);

    let active_bytes = fs::read(music_dir.join("active.mp3")).expect("read active file");
    let active_stream = get_raw(&client, &primary.url("/api/stream/55"), None).await;
    assert_eq!(active_stream.status(), StatusCode::OK);
    assert_eq!(
        active_stream.bytes().await.expect("active body").as_ref(),
        active_bytes.as_slice()
    );
    // Disk changes picked up by manual reindex without restarting.
    let late_path = music_dir.join("late.mp3");
    put("late.mp3", 77, "late", b"late-audio");
    reindex(&client, &primary).await;
    let with_new = get_json(&client, &primary.url("/api/downloads?sort=name&order=asc")).await;
    assert_eq!(track_ids(&with_new).len(), 7);
    let added = with_new
        .as_array()
        .expect("array")
        .iter()
        .find(|track| track["id"] == json!(77))
        .expect("added track");
    assert_eq!(added["title"], json!("late"));
    assert_eq!(
        added["size"],
        json!(fs::metadata(&late_path).expect("late meta").len())
    );
    let stats = get_json(&client, &primary.url("/api/downloads/stats")).await;
    assert_eq!(stats["totalTracks"], json!(7));
    put(
        "late.mp3",
        77,
        "Late Renamed",
        b"late-audio-updated-content-longer",
    );
    reindex(&client, &primary).await;
    let updated = get_json(&client, &primary.url("/api/downloads")).await;
    let modified = updated
        .as_array()
        .expect("array")
        .iter()
        .find(|track| track["id"] == json!(77))
        .expect("modified track");
    assert_eq!(modified["title"], json!("Late Renamed"));
    let updated_size = fs::metadata(&late_path).expect("updated meta").len();
    assert_eq!(modified["size"], json!(updated_size));
    let updated_stream = get_raw(&client, &primary.url("/api/stream/77"), None).await;
    let updated_body = updated_stream.bytes().await.expect("updated body");
    assert_eq!(
        updated_body.as_ref(),
        fs::read(&late_path).expect("read updated file").as_slice()
    );
    fs::remove_file(&late_path).expect("remove late file");
    reindex(&client, &primary).await;
    let after_remove = get_json(&client, &primary.url("/api/downloads")).await;
    assert!(
        !track_ids(&after_remove).contains(&77),
        "stale track after disk removal: {after_remove}"
    );
    assert_eq!(track_ids(&after_remove).len(), 6);
    // Removal through API deletes the file, updates stats and clears history.
    let beta_path = music_dir.join("beta.mp3");
    let beta_size = fs::metadata(&beta_path).expect("beta meta").len();
    let delete_req = client
        .delete(primary.url("/api/downloads"))
        .json(&json!([10]));
    let delete_resp = delete_req.send().await.expect("DELETE downloads");
    assert_eq!(delete_resp.status(), StatusCode::OK);
    assert!(!beta_path.exists(), "deleted file must be gone from disk");
    let after_delete = get_json(&client, &primary.url("/api/downloads")).await;
    assert!(!track_ids(&after_delete).contains(&10));
    assert_eq!(track_ids(&after_delete).len(), 5);
    let stats = get_json(&client, &primary.url("/api/downloads/stats")).await;
    assert_eq!(stats["totalTracks"], json!(5));
    assert_eq!(stats["totalDeleted"], json!(1));
    assert_eq!(stats["totalDeletedBytes"], json!(beta_size));
    let history = stats["recentDeleted"].as_array().expect("history");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0]["id"], json!(10));
    assert_eq!(history[0]["size"], json!(beta_size));
    let clear_req = client.delete(primary.url("/api/downloads/stats"));
    let clear = clear_req.send().await.expect("DELETE stats");
    assert_eq!(clear.status(), StatusCode::OK);
    let cleared = get_json(&client, &primary.url("/api/downloads/stats")).await;
    assert!(
        cleared["recentDeleted"]
            .as_array()
            .expect("history")
            .is_empty()
    );
    assert_eq!(cleared["totalDeleted"], json!(1));
}
