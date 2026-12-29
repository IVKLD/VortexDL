use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    body::Body,
    extract::{Query, State},
    http::{
        HeaderValue, StatusCode,
        header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE},
    },
    response::Response,
};
use futures::stream;
use mime_guess::from_path;
use serde::Deserialize;
use tokio::io::AsyncReadExt;
use url::Url;
use utoipa::IntoParams;

use crate::{api::errors::ApiError, app::AppState, downloader::DownloadTask};

#[derive(Deserialize, IntoParams)]
pub struct DirectDownloadQuery {
    #[param(value_type = String)]
    pub url: Url,
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn encode_filename_header(filename: &str) -> String {
    let ascii_fallback: String = filename
        .chars()
        .map(|c| match c {
            ' '..='~' if c != '"' && c != '\\' => c,
            _ => '_',
        })
        .collect();

    let mut utf8_encoded = String::with_capacity(filename.len());
    for byte in filename.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                utf8_encoded.push(*byte as char);
            }
            b => utf8_encoded.push_str(&format!("%{b:02X}")),
        }
    }

    format!("attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{utf8_encoded}")
}

#[utoipa::path(
    method(get),
    path = "/api/download/direct",
    params(DirectDownloadQuery),
    responses(
        (status = 200, description = "Audio file streamed directly to browser without saving to library")
    )
)]
pub async fn direct_download(
    State(state): State<AppState>,
    Query(query): Query<DirectDownloadQuery>,
) -> Result<Response, ApiError> {
    let downloader = state.track_downloader();
    let tracks = downloader.discover_tracks(&query.url).await?;
    let Some(track) = tracks.into_iter().next() else {
        return Err(ApiError::not_found("No downloadable track found for URL"));
    };

    let naming_template = state
        .settings
        .read()
        .await
        .downloads
        .naming_template
        .clone();

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_dir =
        std::env::temp_dir().join(format!("vortex_direct_{}_{nanos}", std::process::id()));
    tokio::fs::create_dir_all(&temp_dir).await?;
    let _guard = TempDirGuard(temp_dir.clone());

    let mut task = DownloadTask::new(&track, &naming_template, &temp_dir);
    let Some(info) = downloader.download(&mut task, None, None).await? else {
        return Err(ApiError::internal("Download canceled"));
    };

    let file = tokio::fs::File::open(&info.file_path).await?;
    let file_len = file.metadata().await?.len();
    let filename = info
        .file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("track.mp3");
    let mime = from_path(&info.file_path).first_or_octet_stream();
    let disposition = encode_filename_header(filename);

    const CHUNK_SIZE: usize = 64 * 1024;
    let body_stream = stream::unfold((file, _guard), |(mut file, guard)| async move {
        let mut buf = vec![0u8; CHUNK_SIZE];
        match file.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<Vec<u8>, std::io::Error>(buf), (file, guard)))
            }
            Err(err) => Some((Err(err), (file, guard))),
        }
    });

    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, mime.as_ref())
        .header(CONTENT_LENGTH, file_len)
        .body(Body::from_stream(body_stream))?;

    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response.headers_mut().insert(CONTENT_DISPOSITION, value);
    }

    Ok(response)
}
