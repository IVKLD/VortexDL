use std::pin::Pin;

use axum::{
    body::{Body, Bytes},
    http::{HeaderValue, StatusCode},
    response::Response,
};
use futures::{Stream, StreamExt};
use reqwest::{
    Client,
    header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, USER_AGENT},
};

use crate::{
    infra::net::DEFAULT_USER_AGENT,
    providers::{ByteRange, HlsPlaylist, HlsSegment, ProviderError},
};

type SegmentByteStream = Pin<Box<dyn Stream<Item = Result<Bytes, reqwest::Error>> + Send>>;

struct HlsStreamState {
    client: Client,
    segments: std::vec::IntoIter<HlsSegment>,
    current_stream: Option<SegmentByteStream>,
    current_offset: u64,
    req_range: Option<(u64, u64)>,
}

#[derive(Clone)]
pub struct HlsStreamer {
    client: Client,
    playlist: HlsPlaylist,
}

impl HlsStreamer {
    pub fn new(client: Client, playlist: HlsPlaylist) -> Self {
        Self { client, playlist }
    }

    async fn fetch_manifest(client: &Client, url: &str) -> Result<String, ProviderError> {
        let manifest = client
            .get(url)
            .header(USER_AGENT, DEFAULT_USER_AGENT)
            .send()
            .await?
            .text()
            .await?;
        Ok(manifest)
    }

    pub async fn fetch_playlist(client: &Client, url: &str) -> Result<HlsPlaylist, ProviderError> {
        let manifest = Self::fetch_manifest(client, url).await?;
        let mut playlist = HlsPlaylist::parse(&manifest, url)?;

        if let Some(nested_url) = playlist.single_nested_playlist_url() {
            let nested_url = nested_url.to_string();
            let nested_manifest = Self::fetch_manifest(client, &nested_url).await?;
            playlist = HlsPlaylist::parse(&nested_manifest, &nested_url)?;
        }

        if playlist.total_size.is_none() {
            Self::resolve_segment_metadata(client, &mut playlist).await?;
        }

        Ok(playlist)
    }

    async fn resolve_segment_metadata(
        client: &Client,
        playlist: &mut HlsPlaylist,
    ) -> Result<(), ProviderError> {
        let targets: Vec<(usize, String)> = playlist
            .segments
            .iter()
            .enumerate()
            .map(|(idx, seg)| (idx, seg.url.clone()))
            .collect();

        let mut results: Vec<(usize, Option<u64>, Option<String>)> = futures::stream::iter(targets)
            .map(|(idx, url)| {
                let client = client.clone();
                async move {
                    let (len, ct) = fetch_segment_head(&client, &url).await?;
                    Ok::<_, ProviderError>((idx, len, ct))
                }
            })
            .buffer_unordered(16)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;

        results.sort_unstable_by_key(|(idx, _, _)| *idx);

        if let Some((_, _, first_ct)) = results.first() {
            playlist.content_type = first_ct.clone();
        }

        let sizes: Option<Vec<u64>> = results.into_iter().map(|(_, len, _)| len).collect();
        if let Some(sizes) = sizes {
            playlist.apply_segment_sizes(&sizes);
        }

        Ok(())
    }

    pub async fn stream(
        self,
        range_header: Option<&HeaderValue>,
    ) -> Result<Response, ProviderError> {
        let range_str = range_header.and_then(|h| h.to_str().ok());
        let (req_range, status) = match self.playlist.total_size {
            Some(ts) => match ByteRange::parse(range_str, ts) {
                ByteRange::Partial(start, end) => (Some((start, end)), StatusCode::PARTIAL_CONTENT),
                ByteRange::Unsatisfiable => {
                    return Ok(Response::builder()
                        .status(StatusCode::RANGE_NOT_SATISFIABLE)
                        .header(CONTENT_RANGE, format!("bytes */{ts}"))
                        .body(Body::empty())?);
                }
                ByteRange::Full => (None, StatusCode::OK),
            },
            None => (None, StatusCode::OK),
        };

        let segments = match req_range {
            Some((start, end)) => self.playlist.segments_in_range(start, end),
            None => self.playlist.segments,
        };

        let initial_offset = segments
            .first()
            .and_then(|seg| seg.byte_range)
            .map_or(0, |(start, _)| start);

        let mut state = HlsStreamState {
            client: self.client,
            segments: segments.into_iter(),
            current_stream: None,
            current_offset: initial_offset,
            req_range,
        };

        let first_chunk = match state.poll_first_chunk().await {
            Ok(Some(chunk)) => chunk,
            Ok(None) => Bytes::new(),
            Err(e)
                if e.status()
                    .is_some_and(|s| s.as_u16() == 403 || s.as_u16() == 401) =>
            {
                return Err(ProviderError::HlsStreamExpired);
            }
            Err(e) => return Err(e.into()),
        };

        let first_chunk = match (initial_offset == 0, self.playlist.duration_seconds) {
            (true, Some(dur)) => patch_fmp4_duration(first_chunk, dur),
            _ => first_chunk,
        };

        let content_type = self
            .playlist
            .content_type
            .as_deref()
            .unwrap_or_else(|| {
                if first_chunk.get(4..8) == Some(b"ftyp") {
                    "audio/mp4"
                } else {
                    "audio/mpeg"
                }
            })
            .to_string();

        let accept_ranges = if self.playlist.total_size.is_some() {
            "bytes"
        } else {
            "none"
        };

        let stream = state.into_response_stream(first_chunk);
        let mut builder = Response::builder()
            .status(status)
            .header(CONTENT_TYPE, content_type)
            .header(ACCEPT_RANGES, accept_ranges);

        if let Some((start, end)) = req_range {
            let chunk_len = end - start + 1;
            builder = builder.header(CONTENT_LENGTH, chunk_len.to_string());
            if let Some(total_size) = self.playlist.total_size {
                builder =
                    builder.header(CONTENT_RANGE, format!("bytes {start}-{end}/{total_size}"));
            }
        } else if let Some(total_size) = self.playlist.total_size {
            builder = builder.header(CONTENT_LENGTH, total_size.to_string());
        }

        Ok(builder.body(Body::from_stream(stream))?)
    }
}

impl HlsStreamState {
    async fn poll_first_chunk(&mut self) -> Result<Option<Bytes>, reqwest::Error> {
        let Some(seg) = self.segments.next() else {
            return Ok(None);
        };

        let mut stream = fetch_segment_stream(&self.client, &seg).await?;
        let first = stream.next().await.transpose()?;
        self.current_stream = Some(stream);
        Ok(first)
    }

    fn into_response_stream(
        self,
        first_chunk: Bytes,
    ) -> Pin<Box<dyn Stream<Item = Result<Bytes, reqwest::Error>> + Send>> {
        let initial = (!first_chunk.is_empty()).then_some(first_chunk);

        Box::pin(futures::stream::unfold(
            (self, initial),
            |(mut state, mut buffered)| async move {
                loop {
                    if state.is_past_range() {
                        return None;
                    }
                    if let Some(buf) = buffered.take()
                        && let Some(chunk) = state.slice_chunk(buf)
                    {
                        return Some((Ok(chunk), (state, None)));
                    }

                    if let Some(ref mut stream) = state.current_stream {
                        match stream.next().await {
                            Some(Ok(bytes)) => {
                                if let Some(chunk) = state.slice_chunk(bytes) {
                                    return Some((Ok(chunk), (state, None)));
                                }
                                continue;
                            }
                            Some(Err(e)) => return Some((Err(e), (state, None))),
                            None => {
                                state.current_stream = None;
                            }
                        }
                    }

                    let next_seg = state.segments.next()?;

                    match fetch_segment_stream(&state.client, &next_seg).await {
                        Ok(stream) => state.current_stream = Some(stream),
                        Err(e) => return Some((Err(e), (state, None))),
                    }
                }
            },
        ))
    }

    fn is_past_range(&self) -> bool {
        self.req_range
            .is_some_and(|(_, req_end)| self.current_offset > req_end)
    }

    fn slice_chunk(&mut self, chunk: Bytes) -> Option<Bytes> {
        let chunk_len = chunk.len() as u64;
        let chunk_start = self.current_offset;
        let chunk_end = chunk_start + chunk_len;
        self.current_offset = chunk_end;

        let Some((req_start, req_end)) = self.req_range else {
            return Some(chunk);
        };

        if chunk_end <= req_start || chunk_start > req_end {
            return None;
        }

        let slice_start = req_start.saturating_sub(chunk_start) as usize;
        let slice_end = ((req_end + 1).min(chunk_end) - chunk_start) as usize;

        (slice_start < slice_end).then(|| chunk.slice(slice_start..slice_end))
    }
}

async fn fetch_segment_head(
    client: &Client,
    url: &str,
) -> Result<(Option<u64>, Option<String>), ProviderError> {
    let res = client
        .head(url)
        .header(USER_AGENT, DEFAULT_USER_AGENT)
        .send()
        .await?;
    let status = res.status();
    if matches!(status.as_u16(), 401 | 403) {
        return Err(ProviderError::HlsStreamExpired);
    }
    if !status.is_success() {
        return Ok((None, None));
    }
    let len = res
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&n| n > 0);
    let ct = res
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .filter(|s| s.starts_with("audio/"))
        .map(str::to_string);
    Ok((len, ct))
}

async fn fetch_segment_stream(
    client: &Client,
    seg: &HlsSegment,
) -> Result<SegmentByteStream, reqwest::Error> {
    let mut req = client.get(&seg.url).header(USER_AGENT, DEFAULT_USER_AGENT);
    if let Some((start, end)) = seg.upstream_range {
        req = req.header("Range", format!("bytes={start}-{end}"));
    }

    let res = req.send().await?.error_for_status()?;
    Ok(Box::pin(res.bytes_stream()))
}

fn patch_fmp4_duration(chunk: Bytes, duration_seconds: f64) -> Bytes {
    if chunk.get(4..8) != Some(b"ftyp") || !duration_seconds.is_finite() || duration_seconds <= 0.0
    {
        return chunk;
    }

    let mut data = chunk.to_vec();
    let end = data.len();
    patch_mp4_boxes(&mut data, 0, end, duration_seconds, None);
    Bytes::from(data)
}

fn patch_mp4_boxes(
    data: &mut [u8],
    start: usize,
    end: usize,
    duration_seconds: f64,
    movie_timescale: Option<u32>,
) {
    let mut i = start;
    let mut mvhd_ts = movie_timescale;

    while i + 8 <= end {
        let size = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        if size < 8 || i + size > end {
            break;
        }
        let btype = [data[i + 4], data[i + 5], data[i + 6], data[i + 7]];
        match &btype {
            b"mvhd" | b"mdhd" => {
                if let Some(ts) = patch_timed_box(&mut data[i..i + size], duration_seconds)
                    && &btype == b"mvhd"
                {
                    mvhd_ts = Some(ts);
                }
            }
            b"tkhd" => {
                if let Some(ts) = mvhd_ts {
                    patch_tkhd_box(&mut data[i..i + size], duration_seconds, ts);
                }
            }
            b"moov" | b"trak" | b"mdia" => {
                patch_mp4_boxes(data, i + 8, i + size, duration_seconds, mvhd_ts);
            }
            _ => {}
        }
        i += size;
    }
}

fn patch_timed_box(box_data: &mut [u8], duration_seconds: f64) -> Option<u32> {
    let version = *box_data.get(8)?;
    if version == 0 {
        let ts = u32::from_be_bytes(box_data.get(20..24)?.try_into().ok()?);
        let dur = u32::from_be_bytes(box_data.get(24..28)?.try_into().ok()?);
        if dur == 0 && ts > 0 {
            let new_dur = (duration_seconds * f64::from(ts)).round() as u32;
            box_data[24..28].copy_from_slice(&new_dur.to_be_bytes());
        }
        Some(ts)
    } else {
        let ts = u32::from_be_bytes(box_data.get(28..32)?.try_into().ok()?);
        let dur = u64::from_be_bytes(box_data.get(32..40)?.try_into().ok()?);
        if dur == 0 && ts > 0 {
            let new_dur = (duration_seconds * f64::from(ts)).round() as u64;
            box_data[32..40].copy_from_slice(&new_dur.to_be_bytes());
        }
        Some(ts)
    }
}

fn patch_tkhd_box(box_data: &mut [u8], duration_seconds: f64, movie_timescale: u32) {
    let Some(&version) = box_data.get(8) else {
        return;
    };
    if movie_timescale == 0 {
        return;
    }
    if version == 0 {
        if let Some(slice) = box_data.get_mut(28..32)
            && u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]) == 0
        {
            let new_dur = (duration_seconds * f64::from(movie_timescale)).round() as u32;
            slice.copy_from_slice(&new_dur.to_be_bytes());
        }
    } else if let Some(slice) = box_data.get_mut(36..44)
        && u64::from_be_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]) == 0
    {
        let new_dur = (duration_seconds * f64::from(movie_timescale)).round() as u64;
        slice.copy_from_slice(&new_dur.to_be_bytes());
    }
}
