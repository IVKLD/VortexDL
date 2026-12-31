use serde_json::Value;
use yt_audio_downloader::VideoMetadata;

pub(super) fn video_from_item(item: &Value) -> Option<VideoMetadata> {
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

fn make_video(
    id: String,
    title: String,
    author: String,
    duration_seconds: u64,
    thumbnail_url: Option<String>,
) -> VideoMetadata {
    VideoMetadata {
        id,
        title,
        author,
        duration_seconds,
        view_count: 0,
        thumbnail_url,
        description: None,
    }
}

fn text_from_pointers(value: &Value, pointers: &[&str]) -> String {
    pointers
        .iter()
        .find_map(|pointer| value.pointer(pointer).and_then(Value::as_str))
        .unwrap_or("Unknown")
        .to_string()
}

fn video_from_playlist_renderer(video: &Value) -> Option<VideoMetadata> {
    let id = video.get("videoId").and_then(Value::as_str)?.to_string();
    let title = text_from_pointers(video, &["/title/runs/0/text", "/title/simpleText"]);
    let author = text_from_pointers(
        video,
        &["/shortBylineText/runs/0/text", "/ownerText/runs/0/text"],
    );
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
    Some(make_video(
        id,
        title,
        author,
        duration_seconds,
        thumbnail_url,
    ))
}

fn video_from_video_renderer(video: &Value) -> Option<VideoMetadata> {
    let id = video.get("videoId").and_then(Value::as_str)?.to_string();
    let title = text_from_pointers(video, &["/title/runs/0/text", "/title/simpleText"]);
    let author = text_from_pointers(
        video,
        &["/ownerText/runs/0/text", "/shortBylineText/runs/0/text"],
    );
    let duration_seconds = video
        .pointer("/lengthText/simpleText")
        .and_then(Value::as_str)
        .and_then(parse_timestamp)
        .unwrap_or(0);
    let thumbnail_url = last_thumbnail(video.pointer("/thumbnail/thumbnails"));
    Some(make_video(
        id,
        title,
        author,
        duration_seconds,
        thumbnail_url,
    ))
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
    let title = text_from_pointers(metadata, &["/title/content"]);
    let author = text_from_pointers(
        metadata,
        &["/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content"],
    );

    let thumbnail_view = lockup
        .pointer("/contentImage/thumbnailViewModel")
        .unwrap_or(lockup);
    let thumbnail_url = last_thumbnail(thumbnail_view.pointer("/image/sources"));
    let duration_seconds = thumbnail_view
        .get("overlays")
        .and_then(find_badge_duration)
        .unwrap_or(0);
    Some(make_video(
        id.to_string(),
        title,
        author,
        duration_seconds,
        thumbnail_url,
    ))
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
