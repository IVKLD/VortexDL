use std::collections::HashSet;

use serde_json::{Value, json};
use url::Url;
use yt_audio_downloader::{Client, VideoMetadata, YoutubeAudioError};

use crate::{
    domain::DiscoveredTrack,
    infra::net,
    providers::{
        ProviderError,
        youtube::{ClientBuilder, YouTubeProvider},
    },
};

pub struct ResolvedYouTubePlaylist {
    pub id: String,
    pub title: String,
    pub author: String,
    pub artwork_url: Option<String>,
    pub permalink_url: String,
    pub tracks: Vec<DiscoveredTrack>,
}

impl YouTubeProvider {
    pub async fn resolve_playlist(
        &self,
        url: &Url,
    ) -> Result<ResolvedYouTubePlaylist, ProviderError> {
        let playlist_id = yt_audio_downloader::extract_playlist_id(url.as_str())
            .filter(|id| !id.is_empty())
            .ok_or_else(|| ProviderError::NotAPlaylist(url.to_string()))?;

        match resolve_playlist_with_client(&self.client, url, &playlist_id).await {
            Ok(playlist) => Ok(playlist),
            Err(direct_err) => {
                let settings = self.settings.read().await.clone();
                if !settings.network.use_proxy || settings.network.fallback_proxies.is_empty() {
                    return Err(direct_err);
                }

                let settings_clone = settings.clone();
                let target_url = url.clone();

                net::race_proxies(
                    &settings.network.fallback_proxies,
                    settings.network.max_concurrent_proxies,
                    move |proxy| {
                        let settings = settings_clone.clone();
                        let url = target_url.clone();
                        let playlist_id = playlist_id.clone();

                        async move {
                            let client = ClientBuilder::new(&settings)
                                .with_proxy(Some(&proxy))
                                .build()
                                .await?;
                            resolve_playlist_with_client(&client, &url, &playlist_id).await
                        }
                    },
                )
                .await
            }
        }
    }
}

async fn resolve_playlist_with_client(
    client: &Client,
    url: &Url,
    playlist_id: &str,
) -> Result<ResolvedYouTubePlaylist, ProviderError> {
    let mut page_title = None;
    let mut page_author = None;

    if let Ok(page) = fetch_playlist_page(client, playlist_id).await {
        page_title = page.title.filter(|title| !title.trim().is_empty());
        page_author = page.author.filter(|author| !author.trim().is_empty());
        if !page.videos.is_empty() {
            return Ok(build_resolved(
                url,
                playlist_id,
                page_title,
                page_author,
                page.videos,
            ));
        }
    }

    let videos = client.fetch_playlist(playlist_id).await?;
    Ok(build_resolved(
        url,
        playlist_id,
        page_title,
        page_author,
        videos,
    ))
}

fn build_resolved(
    url: &Url,
    playlist_id: &str,
    title: Option<String>,
    author: Option<String>,
    videos: Vec<VideoMetadata>,
) -> ResolvedYouTubePlaylist {
    let tracks: Vec<DiscoveredTrack> = videos.iter().map(DiscoveredTrack::from).collect();
    let author = author
        .or_else(|| videos.first().map(|video| video.author.clone()))
        .filter(|author| !author.trim().is_empty())
        .unwrap_or_else(|| "YouTube".to_string());
    let artwork_url = tracks
        .first()
        .and_then(|track| track.artwork_url.as_ref())
        .map(|url| url.to_string());

    ResolvedYouTubePlaylist {
        id: playlist_id.to_string(),
        title: title.unwrap_or_else(|| "YouTube Playlist".to_string()),
        author,
        artwork_url,
        permalink_url: url.to_string(),
        tracks,
    }
}

struct PlaylistPage {
    title: Option<String>,
    author: Option<String>,
    videos: Vec<VideoMetadata>,
}

async fn fetch_playlist_page(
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

pub(super) fn extract_initial_data(html: &str) -> Option<Value> {
    let marker = "var ytInitialData";
    let marker_pos = html.find(marker).or_else(|| html.find("ytInitialData"))?;
    let after_marker = &html[marker_pos..];
    let equals_pos = after_marker.find('=')?;
    let after_equals = after_marker[equals_pos + 1..].trim_start();
    let object_start = after_equals.find('{')?;
    let object = extract_json_object(&after_equals[object_start..])?;
    serde_json::from_str(object).ok()
}

fn extract_json_object(input: &str) -> Option<&str> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (index, ch) in input.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(&input[..index + ch.len_utf8()]);
                }
            }
            _ => {}
        }
    }

    None
}

pub(super) fn extract_playlist_title(data: &Value) -> Option<String> {
    data.pointer("/metadata/playlistMetadataRenderer/title")
        .and_then(Value::as_str)
        .or_else(|| {
            data.pointer(
                "/header/pageHeaderRenderer/content/pageHeaderViewModel/title/dynamicTextViewModel/text/content",
            )
            .and_then(Value::as_str)
        })
        .map(str::to_string)
}

pub(super) fn extract_playlist_author(data: &Value) -> Option<String> {
    data.pointer(
        "/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/avatarStack/avatarStackViewModel/text/content",
    )
    .and_then(Value::as_str)
    .map(str::to_string)
}

fn playlist_sections(data: &Value) -> Option<&Vec<Value>> {
    data.pointer(
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents",
    )
    .or_else(|| {
        data.pointer(
            "/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents",
        )
    })
    .and_then(Value::as_array)
}

fn section_items(section: &Value) -> Option<&Vec<Value>> {
    section
        .pointer("/itemSectionRenderer/contents")
        .and_then(Value::as_array)
}

pub(super) fn extract_playlist_continuation(data: &Value) -> Option<String> {
    if let Some(sections) = playlist_sections(data) {
        for section in sections {
            if let Some(items) = section_items(section)
                && let Some(token) = items.iter().find_map(continuation_token_from_item)
            {
                return Some(token);
            }
        }
    }

    data.pointer(
        "/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/itemSectionRenderer/contents/0/playlistVideoListRenderer/contents",
    )
    .and_then(Value::as_array)?
    .iter()
    .find_map(continuation_token_from_item)
}

fn continuation_token_from_item(item: &Value) -> Option<String> {
    item.pointer(
        "/continuationItemViewModel/continuationCommand/innertubeCommand/continuationCommand/token",
    )
    .or_else(|| {
        item.pointer(
            "/continuationItemRenderer/continuationEndpoint/continuationCommand/token",
        )
    })
    .or_else(|| {
        item.pointer(
            "/continuationItemRenderer/continuationEndpoint/continuationCommand/innertubeCommand/continuationCommand/token",
        )
    })
    .and_then(Value::as_str)
    .filter(|token| !token.is_empty())
    .map(str::to_string)
}

pub(super) fn extract_continuation_page(response: &Value) -> (Vec<VideoMetadata>, Option<String>) {
    let mut raw_items: Vec<&Value> = Vec::new();
    if let Some(actions) = response
        .get("onResponseReceivedActions")
        .and_then(Value::as_array)
    {
        for action in actions {
            if let Some(items) = action
                .pointer("/appendContinuationItemsAction/continuationItems")
                .or_else(|| action.pointer("/reloadContinuationItemsCommand/continuationItems"))
                .and_then(Value::as_array)
            {
                raw_items.extend(items.iter());
            }
        }
    }
    if raw_items.is_empty()
        && let Some(items) = response
            .pointer("/continuationContents/playlistVideoListContinuation/contents")
            .and_then(Value::as_array)
    {
        raw_items.extend(items.iter());
    }

    let mut flat = Vec::new();
    for item in raw_items {
        flatten_continuation_item(item, &mut flat);
    }

    let mut videos = Vec::new();
    let mut next_token = None;
    for item in flat {
        if next_token.is_none() {
            next_token = continuation_token_from_item(item);
        }
        if let Some(video) = video_from_item(item) {
            videos.push(video);
        }
    }
    (videos, next_token)
}

fn flatten_continuation_item<'a>(item: &'a Value, out: &mut Vec<&'a Value>) {
    if let Some(contents) = item
        .pointer("/itemSectionRenderer/contents")
        .and_then(Value::as_array)
    {
        for child in contents {
            flatten_continuation_item(child, out);
        }
    } else {
        out.push(item);
    }
}

pub(super) fn extract_playlist_videos(data: &Value) -> Vec<VideoMetadata> {
    let mut videos = Vec::new();
    let Some(sections) = playlist_sections(data) else {
        return videos;
    };

    for section in sections {
        let Some(items) = section_items(section) else {
            continue;
        };

        for item in items {
            if let Some(video) = video_from_item(item) {
                videos.push(video);
            }
        }
    }

    videos
}

fn video_from_item(item: &Value) -> Option<VideoMetadata> {
    if let Some(renderer) = item.get("playlistVideoRenderer") {
        return video_from_playlist_renderer(renderer);
    }
    if let Some(renderer) = item.get("lockupViewModel") {
        return video_from_lockup(renderer);
    }
    if let Some(renderer) = item.pointer("/richItemRenderer/content/videoRenderer") {
        return video_from_video_renderer(renderer);
    }
    None
}

fn video_from_playlist_renderer(video: &Value) -> Option<VideoMetadata> {
    let id = video.get("videoId").and_then(Value::as_str)?.to_string();
    let title = video
        .pointer("/title/runs/0/text")
        .or_else(|| video.pointer("/title/simpleText"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_string();
    let author = video
        .pointer("/shortBylineText/runs/0/text")
        .or_else(|| video.pointer("/ownerText/runs/0/text"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_string();
    let duration_seconds = video
        .get("lengthSeconds")
        .and_then(Value::as_str)
        .and_then(|value| value.parse().ok())
        .or_else(|| {
            video
                .pointer("/lengthText/simpleText")
                .and_then(Value::as_str)
                .and_then(parse_timestamp)
        })
        .unwrap_or(0);
    let thumbnail_url = last_thumbnail(video.pointer("/thumbnail/thumbnails"));

    Some(VideoMetadata {
        id,
        title,
        author,
        duration_seconds,
        view_count: 0,
        thumbnail_url,
        description: None,
    })
}

fn video_from_video_renderer(video: &Value) -> Option<VideoMetadata> {
    let id = video.get("videoId").and_then(Value::as_str)?.to_string();
    let title = video
        .pointer("/title/runs/0/text")
        .or_else(|| video.pointer("/title/simpleText"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_string();
    let author = video
        .pointer("/ownerText/runs/0/text")
        .or_else(|| video.pointer("/shortBylineText/runs/0/text"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_string();
    let duration_seconds = video
        .pointer("/lengthText/simpleText")
        .and_then(Value::as_str)
        .and_then(parse_timestamp)
        .unwrap_or(0);
    let thumbnail_url = last_thumbnail(video.pointer("/thumbnail/thumbnails"));

    Some(VideoMetadata {
        id,
        title,
        author,
        duration_seconds,
        view_count: 0,
        thumbnail_url,
        description: None,
    })
}

fn video_from_lockup(lockup: &Value) -> Option<VideoMetadata> {
    let id = lockup.get("contentId").and_then(Value::as_str)?;
    if id.is_empty() {
        return None;
    }
    if let Some(content_type) = lockup.get("contentType").and_then(Value::as_str)
        && content_type != "LOCKUP_CONTENT_TYPE_VIDEO"
    {
        return None;
    }

    let metadata = lockup
        .pointer("/metadata/lockupMetadataViewModel")
        .unwrap_or(lockup);
    let title = metadata
        .pointer("/title/content")
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_string();
    let author = metadata
        .pointer("/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content")
        .and_then(Value::as_str)
        .unwrap_or("Unknown")
        .to_string();

    let thumbnail_view = lockup
        .pointer("/contentImage/thumbnailViewModel")
        .unwrap_or(lockup);
    let thumbnail_url = last_thumbnail(thumbnail_view.pointer("/image/sources"));
    let duration_seconds = thumbnail_view
        .get("overlays")
        .and_then(find_badge_duration)
        .unwrap_or(0);

    Some(VideoMetadata {
        id: id.to_string(),
        title,
        author,
        duration_seconds,
        view_count: 0,
        thumbnail_url,
        description: None,
    })
}

fn last_thumbnail(sources: Option<&Value>) -> Option<String> {
    sources?
        .as_array()?
        .last()?
        .get("url")?
        .as_str()
        .map(str::to_string)
}

fn find_badge_duration(value: &Value) -> Option<u64> {
    match value {
        Value::Object(map) => {
            if let Some(text) = map.get("text").and_then(Value::as_str)
                && let Some(duration) = parse_timestamp(text)
            {
                return Some(duration);
            }
            for child in map.values() {
                if let Some(duration) = find_badge_duration(child) {
                    return Some(duration);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(find_badge_duration),
        _ => None,
    }
}

fn parse_timestamp(value: &str) -> Option<u64> {
    let parts: Vec<u64> = value
        .trim()
        .split(':')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let seconds = parts.into_iter().fold(0u64, |acc, part| acc * 60 + part);
    (seconds > 0).then_some(seconds)
}
