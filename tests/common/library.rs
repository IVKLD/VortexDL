use axum::http::StatusCode;
use reqwest::Client;

use crate::common::{ServerProcess, http::post_status, tracks::write_track};

#[allow(dead_code)] // Used by the e2e binary only.
pub const PROBE_TRACK_ID: i64 = 424242;

impl ServerProcess {
    pub async fn reindex(&self, client: &Client) {
        let status = post_status(client, &self.url("/api/library/reindex")).await;
        assert_eq!(status, StatusCode::OK, "POST /api/library/reindex");
    }
}

#[allow(dead_code)] // Used by the e2e binary only.
pub async fn seed_probe_track(client: &Client, server: &ServerProcess) {
    write_track(
        &server.music_dir().join("probe-track.mp3"),
        PROBE_TRACK_ID,
        "Probe Artist",
        "Probe Track",
        b"probe-audio-bytes",
    );
    server.reindex(client).await;
}
