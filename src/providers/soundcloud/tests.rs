use std::sync::Arc;

use soundcloud_rs::{Client, RetryConfig, StreamSource, StreamType};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{SoundCloudProvider, waveform::normalize_waveform};
use crate::{
    domain::DiscoveredTrack,
    downloader::DownloadTask,
    infra::{FileService, net::HttpClientPool},
    settings::{SettingsManager, UserSettings},
};

#[test]
fn normalize_waveform_scales_samples_to_unit_range() {
    assert_eq!(normalize_waveform(&[0.0, 2.0, 4.0]), vec![0.0, 0.5, 1.0]);
    assert_eq!(normalize_waveform(&[-1.0, 0.5, 1.0]), vec![0.0, 0.5, 1.0]);
    assert!(normalize_waveform(&[0.0, 0.0]).is_empty());
    assert!(normalize_waveform(&[]).is_empty());
}

#[tokio::test]
async fn download_resolved_keeps_missing_permalink_url() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let payload = b"downloaded track bytes";
    let server_payload = payload.to_vec();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("accept");
        let mut buf = [0u8; 1024];
        let _ = socket.read(&mut buf).await;
        let response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: audio/mpeg\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            server_payload.len()
        );
        let _ = socket.write_all(response.as_bytes()).await;
        let _ = socket.write_all(&server_payload).await;
    });

    let client =
        Client::new_with_options(Some("test-client-id".into()), RetryConfig::default(), None)
            .await
            .expect("client");
    let provider = SoundCloudProvider::new(
        Arc::new(client),
        SettingsManager::new(UserSettings::default()),
        HttpClientPool::default(),
    );
    let file_path = FileService::unique_temp_path("vortexdl-sc-download", ".mp3");
    let task = DownloadTask {
        track: DiscoveredTrack {
            id: 42,
            title: "Track".to_string(),
            artist: "Artist".to_string(),
            artwork_url: None,
            permalink_url: None,
            duration_ms: None,
        },
        file_path: file_path.clone(),
    };
    let stream = StreamSource {
        url: format!("http://{addr}/track.mp3"),
        stream_type: StreamType::Progressive,
        proxy_url: None,
    };

    provider
        .download_resolved(&task, &stream, None)
        .await
        .expect("download");

    assert!(task.track.permalink_url.is_none());
    assert_eq!(
        tokio::fs::read(&file_path).await.expect("read file"),
        payload
    );
    let _ = tokio::fs::remove_file(&file_path).await;
}
