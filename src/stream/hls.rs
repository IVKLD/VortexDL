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
            probe_segment_ranges(client, &mut playlist).await;
        }

        Ok(playlist)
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

        let mp4_segments = self.playlist.segments.iter().any(|segment| {
            let path = url::Url::parse(&segment.url)
                .map(|url| url.path().to_ascii_lowercase())
                .unwrap_or_default();
            path.ends_with(".m4s") || path.ends_with(".mp4")
        });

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

        let mut first_chunk = match state.poll_first_chunk().await {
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

        if initial_offset == 0
            && let Some(duration) = self.playlist.duration_seconds
        {
            first_chunk = match state.collect_mp4_init(first_chunk).await {
                Ok(chunk) => chunk,
                Err(e)
                    if e.status()
                        .is_some_and(|s| s.as_u16() == 403 || s.as_u16() == 401) =>
                {
                    return Err(ProviderError::HlsStreamExpired);
                }
                Err(e) => return Err(e.into()),
            };
            first_chunk = patch_fmp4_duration(first_chunk, duration);
        }

        let content_type = self
            .playlist
            .content_type
            .as_deref()
            .unwrap_or_else(|| {
                if first_chunk.get(4..8) == Some(b"ftyp") || mp4_segments {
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

    async fn collect_mp4_init(&mut self, mut buffer: Bytes) -> Result<Bytes, reqwest::Error> {
        if buffer.get(4..8) != Some(b"ftyp") {
            return Ok(buffer);
        }

        loop {
            if mp4_init_status(&buffer) != Mp4InitStatus::NeedMore {
                return Ok(buffer);
            }
            let Some(stream) = self.current_stream.as_mut() else {
                return Ok(buffer);
            };
            let chunk = match stream.next().await {
                Some(Ok(chunk)) => chunk,
                Some(Err(e)) => return Err(e),
                None => return Ok(buffer),
            };
            if chunk.is_empty() {
                continue;
            }
            let mut merged = Vec::with_capacity(buffer.len() + chunk.len());
            merged.extend_from_slice(&buffer);
            merged.extend_from_slice(&chunk);
            buffer = Bytes::from(merged);
        }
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

const PROBE_CONCURRENCY: usize = 32;

async fn probe_segment_ranges(client: &Client, playlist: &mut HlsPlaylist) {
    if playlist.segments.is_empty() {
        return;
    }

    let urls: Vec<String> = playlist
        .segments
        .iter()
        .map(|segment| segment.url.clone())
        .collect();
    let http = client.clone();
    let probe = futures::stream::iter(urls.into_iter().map(|url| {
        let http = http.clone();
        async move {
            let response = http
                .head(&url)
                .header(USER_AGENT, DEFAULT_USER_AGENT)
                .send()
                .await
                .ok()?;
            if !response.status().is_success() {
                return None;
            }
            response.content_length().filter(|&size| size > 0)
        }
    }))
    .buffered(PROBE_CONCURRENCY)
    .collect::<Vec<Option<u64>>>();

    let results = probe.await;
    let sizes: Option<Vec<u64>> = results.into_iter().collect();
    let Some(sizes) = sizes else {
        return;
    };

    let mut offset = 0u64;
    for (segment, size) in playlist.segments.iter_mut().zip(sizes) {
        let start = offset;
        let end = offset + size - 1;
        segment.byte_range = Some((start, end));
        segment.upstream_range = None;
        offset += size;
    }
    playlist.total_size = Some(offset);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BoxHeader {
    kind: [u8; 4],
    header_len: usize,
    size: usize,
    /// `size == 0`: the box extends to the end of the containing range.
    to_end: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BoxRead {
    Box(BoxHeader),
    End,
    Incomplete(Option<[u8; 4]>),
    Invalid,
}

fn read_box(data: &[u8], offset: usize, end: usize) -> BoxRead {
    if offset == end {
        return BoxRead::End;
    }
    if offset > end || end > data.len() {
        return BoxRead::Invalid;
    }
    let remaining = end - offset;
    if remaining < 8 {
        return BoxRead::Incomplete(None);
    }
    let size32 = u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]);
    let kind = [
        data[offset + 4],
        data[offset + 5],
        data[offset + 6],
        data[offset + 7],
    ];
    match size32 {
        0 => BoxRead::Box(BoxHeader {
            kind,
            header_len: 8,
            size: remaining,
            to_end: true,
        }),
        1 => {
            if remaining < 16 {
                return BoxRead::Incomplete(Some(kind));
            }
            let size64 = u64::from_be_bytes([
                data[offset + 8],
                data[offset + 9],
                data[offset + 10],
                data[offset + 11],
                data[offset + 12],
                data[offset + 13],
                data[offset + 14],
                data[offset + 15],
            ]);
            if size64 < 16 {
                return BoxRead::Invalid;
            }
            let Ok(size) = usize::try_from(size64) else {
                return BoxRead::Invalid;
            };
            if size > remaining {
                return BoxRead::Incomplete(Some(kind));
            }
            BoxRead::Box(BoxHeader {
                kind,
                header_len: 16,
                size,
                to_end: false,
            })
        }
        2..=7 => BoxRead::Invalid,
        size => {
            let size = size as usize;
            if size > remaining {
                return BoxRead::Incomplete(Some(kind));
            }
            BoxRead::Box(BoxHeader {
                kind,
                header_len: 8,
                size,
                to_end: false,
            })
        }
    }
}

#[cfg(test)]
pub(super) fn mp4_has_moov(data: &[u8]) -> bool {
    let mut offset = 0usize;
    while offset < data.len() {
        let BoxRead::Box(header) = read_box(data, offset, data.len()) else {
            return false;
        };
        if &header.kind == b"moov" {
            return true;
        }
        offset += header.size;
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mp4InitStatus {
    NeedMore,
    Ready,
    Stop,
}

fn is_post_init_box(kind: &[u8; 4]) -> bool {
    matches!(
        kind,
        b"moof" | b"mdat" | b"styp" | b"sidx" | b"mfra" | b"mfro" | b"emsg" | b"prft"
    )
}

/// Structurally classifies the buffered init-segment prefix.
///
/// Collection stops as soon as a complete `moov` is available, or as soon as the
/// top-level stream reaches boxes that follow the init segment in fragmented MP4
/// (`styp`, `sidx`, `moof`, `mdat`, ...), an invalid box header, or a terminal
/// `size == 0` box other than `moov`. This avoids draining the whole media stream
/// when the init segment does not contain a `moov`.
pub(super) fn mp4_init_status(data: &[u8]) -> Mp4InitStatus {
    let mut offset = 0usize;
    while offset < data.len() {
        let header = match read_box(data, offset, data.len()) {
            BoxRead::Box(header) => header,
            BoxRead::Incomplete(kind) => {
                if kind.is_some_and(|kind| is_post_init_box(&kind)) {
                    return Mp4InitStatus::Stop;
                }
                return Mp4InitStatus::NeedMore;
            }
            BoxRead::Invalid => return Mp4InitStatus::Stop,
            BoxRead::End => break,
        };
        if &header.kind == b"moov" {
            return Mp4InitStatus::Ready;
        }
        if is_post_init_box(&header.kind) || header.to_end {
            return Mp4InitStatus::Stop;
        }
        offset += header.size;
    }
    Mp4InitStatus::NeedMore
}

const U32_DURATION_LIMIT: f64 = 4_294_967_296.0; // 2^32
const U64_DURATION_LIMIT: f64 = 18_446_744_073_709_551_616.0; // 2^64

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DurationEdit {
    U32 { offset: usize, value: u32 },
    U64 { offset: usize, value: u64 },
}

impl DurationEdit {
    fn apply(self, data: &mut [u8]) {
        match self {
            Self::U32 { offset, value } => {
                data[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
            }
            Self::U64 { offset, value } => {
                data[offset..offset + 8].copy_from_slice(&value.to_be_bytes());
            }
        }
    }
}

#[derive(Clone, Copy)]
enum DurationWidth {
    U32,
    U64,
}

/// Converts seconds to media timescale units without saturating on overflow.
fn scaled_duration(duration_seconds: f64, timescale: u32, width: DurationWidth) -> Option<u64> {
    if timescale == 0 {
        return None;
    }
    let scaled = (duration_seconds * f64::from(timescale)).round();
    if !scaled.is_finite() || scaled <= 0.0 {
        return None;
    }
    let limit = match width {
        DurationWidth::U32 => U32_DURATION_LIMIT,
        DurationWidth::U64 => U64_DURATION_LIMIT,
    };
    // `< 2^bits` guarantees the cast below stays in range for both widths.
    (scaled < limit).then_some(scaled as u64)
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, ()> {
    let bytes = data.get(offset..offset + 4).ok_or(())?;
    Ok(u32::from_be_bytes(bytes.try_into().map_err(|_| ())?))
}

fn read_i32(data: &[u8], offset: usize) -> Result<i32, ()> {
    let bytes = data.get(offset..offset + 4).ok_or(())?;
    Ok(i32::from_be_bytes(bytes.try_into().map_err(|_| ())?))
}

fn read_u64(data: &[u8], offset: usize) -> Result<u64, ()> {
    let bytes = data.get(offset..offset + 8).ok_or(())?;
    Ok(u64::from_be_bytes(bytes.try_into().map_err(|_| ())?))
}

fn read_i64(data: &[u8], offset: usize) -> Result<i64, ()> {
    let bytes = data.get(offset..offset + 8).ok_or(())?;
    Ok(i64::from_be_bytes(bytes.try_into().map_err(|_| ())?))
}

/// Patches zero duration fields in a fragmented MP4 init segment.
///
/// Firefox's mp4parse prefers the edit-list duration (`elst`) over `mdhd`/`tkhd`,
/// and derives a provisional duration from buffered ranges when metadata duration
/// is zero. All editable duration fields must therefore be patched together.
/// Planning validates the full box tree first: if any field is already non-zero,
/// a box is malformed/truncated, a version is unsupported, or scaling overflows,
/// the original chunk is returned untouched (all-or-nothing).
pub(super) fn patch_fmp4_duration(chunk: Bytes, duration_seconds: f64) -> Bytes {
    if chunk.get(4..8) != Some(b"ftyp") || !duration_seconds.is_finite() || duration_seconds <= 0.0
    {
        return chunk;
    }

    let Ok(edits) = plan_mp4_duration(&chunk, duration_seconds) else {
        return chunk;
    };
    if edits.is_empty() {
        return chunk;
    }

    let mut data = chunk.to_vec();
    for edit in edits {
        edit.apply(&mut data);
    }
    Bytes::from(data)
}

fn plan_mp4_duration(data: &[u8], duration_seconds: f64) -> Result<Vec<DurationEdit>, ()> {
    let mut edits = Vec::new();
    let mut seen_moov = false;
    let mut offset = 0usize;
    while offset < data.len() {
        let BoxRead::Box(header) = read_box(data, offset, data.len()) else {
            return Err(());
        };
        if &header.kind == b"moov" {
            if seen_moov {
                return Err(());
            }
            seen_moov = true;
            plan_moov(data, offset, header, duration_seconds, &mut edits)?;
        }
        offset += header.size;
    }
    Ok(edits)
}

fn plan_moov(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<(), ()> {
    let payload_start = start + header.header_len;
    let end = start + header.size;

    // Resolve the movie timescale first so `tkhd`/`elst` can use it regardless of
    // child ordering, and reject duplicate `mvhd` boxes as malformed.
    let mut movie_timescale = None;
    let mut offset = payload_start;
    while offset < end {
        let BoxRead::Box(child) = read_box(data, offset, end) else {
            return Err(());
        };
        if &child.kind == b"mvhd" {
            if movie_timescale.is_some() {
                return Err(());
            }
            movie_timescale = Some(plan_timed_box(
                data,
                offset,
                child,
                duration_seconds,
                edits,
            )?);
        }
        offset += child.size;
    }

    offset = payload_start;
    while offset < end {
        let BoxRead::Box(child) = read_box(data, offset, end) else {
            return Err(());
        };
        if &child.kind == b"trak" {
            plan_trak(
                data,
                offset,
                child,
                movie_timescale,
                duration_seconds,
                edits,
            )?;
        }
        offset += child.size;
    }
    Ok(())
}

fn plan_trak(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    movie_timescale: Option<u32>,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<(), ()> {
    let payload_start = start + header.header_len;
    let end = start + header.size;
    let mut offset = payload_start;
    while offset < end {
        let BoxRead::Box(child) = read_box(data, offset, end) else {
            return Err(());
        };
        match &child.kind {
            b"tkhd" => plan_tkhd(
                data,
                offset,
                child,
                movie_timescale,
                duration_seconds,
                edits,
            )?,
            b"edts" => plan_edts(
                data,
                offset,
                child,
                movie_timescale,
                duration_seconds,
                edits,
            )?,
            b"mdia" => plan_mdia(data, offset, child, duration_seconds, edits)?,
            _ => {}
        }
        offset += child.size;
    }
    Ok(())
}

fn plan_edts(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    movie_timescale: Option<u32>,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<(), ()> {
    let payload_start = start + header.header_len;
    let end = start + header.size;
    let mut offset = payload_start;
    while offset < end {
        let BoxRead::Box(child) = read_box(data, offset, end) else {
            return Err(());
        };
        if &child.kind == b"elst" {
            plan_elst(
                data,
                offset,
                child,
                movie_timescale,
                duration_seconds,
                edits,
            )?;
        }
        offset += child.size;
    }
    Ok(())
}

fn plan_mdia(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<(), ()> {
    let payload_start = start + header.header_len;
    let end = start + header.size;
    let mut offset = payload_start;
    while offset < end {
        let BoxRead::Box(child) = read_box(data, offset, end) else {
            return Err(());
        };
        if &child.kind == b"mdhd" {
            plan_timed_box(data, offset, child, duration_seconds, edits)?;
        }
        offset += child.size;
    }
    Ok(())
}

fn plan_timed_box(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<u32, ()> {
    let payload_start = start + header.header_len;
    let end = start + header.size;
    if end - payload_start < 4 {
        return Err(());
    }
    let version = data[payload_start];
    match version {
        0 => {
            if end - payload_start < 20 {
                return Err(());
            }
            let timescale = read_u32(data, payload_start + 12)?;
            let duration = read_u32(data, payload_start + 16)?;
            if timescale == 0 || duration != 0 {
                return Err(());
            }
            let value =
                scaled_duration(duration_seconds, timescale, DurationWidth::U32).ok_or(())?;
            edits.push(DurationEdit::U32 {
                offset: payload_start + 16,
                value: value as u32,
            });
            Ok(timescale)
        }
        1 => {
            if end - payload_start < 32 {
                return Err(());
            }
            let timescale = read_u32(data, payload_start + 20)?;
            let duration = read_u64(data, payload_start + 24)?;
            if timescale == 0 || duration != 0 {
                return Err(());
            }
            let value =
                scaled_duration(duration_seconds, timescale, DurationWidth::U64).ok_or(())?;
            edits.push(DurationEdit::U64 {
                offset: payload_start + 24,
                value,
            });
            Ok(timescale)
        }
        _ => Err(()),
    }
}

fn plan_tkhd(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    movie_timescale: Option<u32>,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<(), ()> {
    let timescale = movie_timescale.filter(|&ts| ts > 0).ok_or(())?;
    let payload_start = start + header.header_len;
    let end = start + header.size;
    if end - payload_start < 4 {
        return Err(());
    }
    match data[payload_start] {
        0 => {
            if end - payload_start < 24 {
                return Err(());
            }
            let duration = read_u32(data, payload_start + 20)?;
            if duration != 0 {
                return Err(());
            }
            let value =
                scaled_duration(duration_seconds, timescale, DurationWidth::U32).ok_or(())?;
            edits.push(DurationEdit::U32 {
                offset: payload_start + 20,
                value: value as u32,
            });
            Ok(())
        }
        1 => {
            if end - payload_start < 36 {
                return Err(());
            }
            let duration = read_u64(data, payload_start + 28)?;
            if duration != 0 {
                return Err(());
            }
            let value =
                scaled_duration(duration_seconds, timescale, DurationWidth::U64).ok_or(())?;
            edits.push(DurationEdit::U64 {
                offset: payload_start + 28,
                value,
            });
            Ok(())
        }
        _ => Err(()),
    }
}

fn plan_elst(
    data: &[u8],
    start: usize,
    header: BoxHeader,
    movie_timescale: Option<u32>,
    duration_seconds: f64,
    edits: &mut Vec<DurationEdit>,
) -> Result<(), ()> {
    let timescale = movie_timescale.filter(|&ts| ts > 0).ok_or(())?;
    let payload_start = start + header.header_len;
    let end = start + header.size;
    if end - payload_start < 8 {
        return Err(());
    }
    let version = data[payload_start];
    let entry_size = match version {
        0 => 12usize,
        1 => 20usize,
        _ => return Err(()),
    };
    let count = read_u32(data, payload_start + 4)? as usize;
    let entries_start = payload_start + 8;
    let entries_end = count
        .checked_mul(entry_size)
        .and_then(|len| entries_start.checked_add(len))
        .ok_or(())?;
    if entries_end > end {
        return Err(());
    }

    let mut playable_entry = None;
    for index in 0..count {
        let entry = entries_start + index * entry_size;
        let media_time = match version {
            0 => i64::from(read_i32(data, entry + 4)?),
            1 => read_i64(data, entry + 8)?,
            _ => return Err(()),
        };
        match media_time {
            -1 => {} // empty edit: keep untouched
            media_time if media_time >= 0 => {
                if playable_entry.is_some() {
                    return Err(());
                }
                playable_entry = Some(entry);
            }
            _ => return Err(()),
        }
    }

    let entry = playable_entry.ok_or(())?;
    match version {
        0 => {
            if read_u32(data, entry)? != 0 {
                return Err(());
            }
            let value =
                scaled_duration(duration_seconds, timescale, DurationWidth::U32).ok_or(())?;
            edits.push(DurationEdit::U32 {
                offset: entry,
                value: value as u32,
            });
        }
        1 => {
            if read_u64(data, entry)? != 0 {
                return Err(());
            }
            let value =
                scaled_duration(duration_seconds, timescale, DurationWidth::U64).ok_or(())?;
            edits.push(DurationEdit::U64 {
                offset: entry,
                value,
            });
        }
        _ => return Err(()),
    }
    Ok(())
}
