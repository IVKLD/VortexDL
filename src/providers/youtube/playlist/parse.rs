use serde_json::Value;
use yt_audio_downloader::VideoMetadata;

use super::renderers::video_from_item;

pub(crate) fn extract_initial_data(html: &str) -> Option<Value> {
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
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == '"' {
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

pub(crate) fn extract_playlist_title(data: &Value) -> Option<String> {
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

pub(crate) fn extract_playlist_author(data: &Value) -> Option<String> {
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

pub(crate) fn extract_playlist_continuation(data: &Value) -> Option<String> {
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

pub(crate) fn extract_continuation_page(response: &Value) -> (Vec<VideoMetadata>, Option<String>) {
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

pub(crate) fn extract_playlist_videos(data: &Value) -> Vec<VideoMetadata> {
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
