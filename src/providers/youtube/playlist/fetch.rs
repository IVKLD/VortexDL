use std::collections::HashSet;

use serde_json::{Value, json};
use yt_audio_downloader::{Client, VideoMetadata, YoutubeAudioError};

use super::parse::{
    extract_continuation_page, extract_initial_data, extract_playlist_author,
    extract_playlist_continuation, extract_playlist_title, extract_playlist_videos,
};
use crate::providers::ProviderError;

pub(super) struct PlaylistPage {
    pub(super) title: Option<String>,
    pub(super) author: Option<String>,
    pub(super) videos: Vec<VideoMetadata>,
}

pub(super) async fn fetch_playlist_page(
    client: &Client,
    playlist_id: &str,
) -> Result<PlaylistPage, ProviderError> {
    client.ensure_proxy_refreshed().await?;
    let http = client.get_http_client().await;
    let page_url = format!("https://www.youtube.com/playlist?list={playlist_id}");
    let response = http
        .get(page_url)
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        return Err(ProviderError::YouTube(YoutubeAudioError::with_status(
            status.as_u16(),
            format!("Failed to fetch YouTube playlist {playlist_id}"),
        )));
    }

    let html = response.text().await?;
    let data = extract_initial_data(&html).ok_or_else(|| {
        ProviderError::YouTube(YoutubeAudioError::new(
            "Failed to parse YouTube playlist page",
        ))
    })?;

    let mut videos = extract_playlist_videos(&data);
    let mut seen_ids: HashSet<String> = videos.iter().map(|video| video.id.clone()).collect();
    let client_version = extract_html_config(&html, "INNERTUBE_CLIENT_VERSION");
    let visitor_data = extract_html_config(&html, "visitorData");
    let mut continuation = extract_playlist_continuation(&data);
    let mut seen_tokens = HashSet::new();

    while let Some(token) = continuation.take() {
        if !seen_tokens.insert(token.clone()) {
            break;
        }
        let Some(ref version) = client_version else {
            tracing::warn!("YouTube playlist continuation skipped: missing client version");
            break;
        };
        match fetch_playlist_continuation(&http, &token, version, visitor_data.as_deref()).await {
            Ok((mut page_videos, next_token)) => {
                for video in page_videos.drain(..) {
                    if seen_ids.insert(video.id.clone()) {
                        videos.push(video);
                    }
                }
                continuation = next_token;
            }
            Err(err) => {
                tracing::warn!("Failed to load YouTube playlist continuation: {err}");
                break;
            }
        }
    }

    let author = extract_playlist_author(&data).or_else(|| {
        videos
            .first()
            .map(|video| video.author.clone())
            .filter(|author| !author.is_empty())
    });
    Ok(PlaylistPage {
        title: extract_playlist_title(&data),
        author,
        videos,
    })
}

fn extract_html_config(html: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\":\"");
    let start = html.find(&needle)? + needle.len();
    let rest = &html[start..];
    let end = rest.find('"')?;
    let value = &rest[..end];
    (!value.is_empty()).then(|| value.to_string())
}

async fn fetch_playlist_continuation(
    http: &reqwest::Client,
    token: &str,
    client_version: &str,
    visitor_data: Option<&str>,
) -> Result<(Vec<VideoMetadata>, Option<String>), ProviderError> {
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": client_version,
        "hl": "en",
        "gl": "US",
    });
    if let Some(visitor) = visitor_data {
        client["visitorData"] = json!(visitor);
    }
    let body = json!({
        "context": { "client": client },
        "continuation": token,
    });

    let mut request = http
        .post("https://www.youtube.com/youtubei/v1/browse")
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Origin", "https://www.youtube.com")
        .header("Referer", "https://www.youtube.com/")
        .header("X-YouTube-Client-Name", "1")
        .header("X-YouTube-Client-Version", client_version);
    if let Some(visitor) = visitor_data {
        request = request.header("X-Goog-Visitor-Id", visitor);
    }
    if let Some(cookies) = yt_audio_downloader::http::get_youtube_cookie_header() {
        request = request.header("Cookie", cookies);
    }

    let response = request.json(&body).send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(ProviderError::YouTube(YoutubeAudioError::with_status(
            status.as_u16(),
            "Failed to fetch YouTube playlist continuation",
        )));
    }
    let value: Value = response.json().await?;
    Ok(extract_continuation_page(&value))
}
