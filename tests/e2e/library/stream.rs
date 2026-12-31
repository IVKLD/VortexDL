use std::fs;

use axum::http::{
    StatusCode,
    header::{ACCEPT_RANGES, CONTENT_RANGE},
};

use crate::{
    common::{
        ServerProcess, TempWorkspace,
        http::{get_raw, test_client},
    },
    support::library::write_full_library,
};

#[tokio::test]
async fn library_stream_supports_http_range_semantics() {
    let client = test_client();
    let workspace = TempWorkspace::new("library-stream");
    let music_dir = workspace.path().join("music");
    write_full_library(&music_dir);
    let server =
        ServerProcess::spawn_with_env("library-stream", &client, music_dir.clone(), Vec::new())
            .await;

    let alpha_path = music_dir.join("alpha-lower.mp3");
    let alpha_bytes = fs::read(&alpha_path).expect("read alpha file");
    let len = alpha_bytes.len() as u64;
    let stream_url = server.url("/api/stream/3");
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
    let active_stream = get_raw(&client, &server.url("/api/stream/55"), None).await;
    assert_eq!(active_stream.status(), StatusCode::OK);
    assert_eq!(
        active_stream.bytes().await.expect("active body").as_ref(),
        active_bytes.as_slice()
    );
}
