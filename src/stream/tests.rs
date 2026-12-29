use axum::body::Bytes;

use super::hls::{Mp4InitStatus, mp4_has_moov, mp4_init_status, patch_fmp4_duration};

fn mp4_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

fn mp4_box_largesize(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = 16u64 + payload.len() as u64;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn mp4_box_to_end(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

fn timed_box_payload(version: u8, timescale: u32, duration: u64) -> Vec<u8> {
    match version {
        1 => {
            let mut payload = vec![0u8; 32];
            payload[0] = 1;
            payload[20..24].copy_from_slice(&timescale.to_be_bytes());
            payload[24..32].copy_from_slice(&duration.to_be_bytes());
            payload
        }
        _ => {
            let mut payload = vec![0u8; 20];
            payload[0] = version;
            payload[12..16].copy_from_slice(&timescale.to_be_bytes());
            payload[16..20].copy_from_slice(&(duration as u32).to_be_bytes());
            payload
        }
    }
}

fn timed_box(kind: &[u8; 4], version: u8, timescale: u32, duration: u64) -> Vec<u8> {
    mp4_box(kind, &timed_box_payload(version, timescale, duration))
}

fn mvhd_box(timescale: u32, duration: u32) -> Vec<u8> {
    timed_box(b"mvhd", 0, timescale, u64::from(duration))
}

fn timed_box_v1(kind: &[u8; 4], timescale: u32, duration: u64) -> Vec<u8> {
    timed_box(kind, 1, timescale, duration)
}

fn mdhd_box_v0(timescale: u32, duration: u32) -> Vec<u8> {
    timed_box(b"mdhd", 0, timescale, u64::from(duration))
}

fn tkhd_box(version: u8, duration: u64) -> Vec<u8> {
    match version {
        0 => {
            let mut payload = vec![0u8; 24];
            payload[0] = 0;
            payload[3] = 3;
            payload[20..24].copy_from_slice(&(duration as u32).to_be_bytes());
            mp4_box(b"tkhd", &payload)
        }
        1 => {
            let mut payload = vec![0u8; 36];
            payload[0] = 1;
            payload[3] = 3;
            payload[28..36].copy_from_slice(&duration.to_be_bytes());
            mp4_box(b"tkhd", &payload)
        }
        _ => {
            let mut payload = vec![0u8; 24];
            payload[0] = version;
            payload[3] = 3;
            mp4_box(b"tkhd", &payload)
        }
    }
}

fn elst_box(version: u8, entries: &[(u64, i64)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&[version, 0, 0, 0]);
    payload.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for &(segment_duration, media_time) in entries {
        if version == 1 {
            payload.extend_from_slice(&segment_duration.to_be_bytes());
            payload.extend_from_slice(&media_time.to_be_bytes());
            payload.extend_from_slice(&0i32.to_be_bytes());
        } else {
            payload.extend_from_slice(&(segment_duration as u32).to_be_bytes());
            payload.extend_from_slice(&(media_time as i32).to_be_bytes());
            payload.extend_from_slice(&0i32.to_be_bytes());
        }
    }
    mp4_box(b"elst", &payload)
}

fn box_layout(data: &[u8], offset: usize) -> Option<(usize, usize)> {
    if offset + 8 > data.len() {
        return None;
    }
    let size32 = u32::from_be_bytes(data[offset..offset + 4].try_into().ok()?);
    match size32 {
        0 => Some((8, data.len() - offset)),
        1 => {
            if offset + 16 > data.len() {
                return None;
            }
            let size = usize::try_from(u64::from_be_bytes(
                data[offset + 8..offset + 16].try_into().ok()?,
            ))
            .ok()?;
            (size >= 16 && offset + size <= data.len()).then_some((16, size))
        }
        size if size < 8 => None,
        size => {
            let size = size as usize;
            (offset + size <= data.len()).then_some((8, size))
        }
    }
}

fn find_box(data: &[u8], start: usize, end: usize, kind: &[u8; 4]) -> Option<(usize, usize)> {
    let mut i = start;
    while i + 8 <= end {
        let (_header_len, size) = box_layout(data, i)?;
        if i + size > end {
            return None;
        }
        if &data[i + 4..i + 8] == kind {
            return Some((i, size));
        }
        i += size;
    }
    None
}

fn child_box(data: &[u8], parent: (usize, usize), kind: &[u8; 4]) -> (usize, usize) {
    let (header_len, _) = box_layout(data, parent.0).expect("parent layout");
    find_box(data, parent.0 + header_len, parent.0 + parent.1, kind).expect("child box")
}

fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(data[offset..offset + 4].try_into().expect("u32"))
}

fn read_u64(data: &[u8], offset: usize) -> u64 {
    u64::from_be_bytes(data[offset..offset + 8].try_into().expect("u64"))
}

fn build_init(mvhd: Vec<u8>, tkhd: Vec<u8>, elst: Vec<u8>, mdhd: Vec<u8>) -> Vec<u8> {
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");
    let edts = mp4_box(b"edts", &elst);
    let mdia = mp4_box(b"mdia", &mdhd);
    let mut trak_body = tkhd;
    trak_body.extend_from_slice(&edts);
    trak_body.extend_from_slice(&mdia);
    let trak = mp4_box(b"trak", &trak_body);
    let mut moov_body = mvhd;
    moov_body.extend_from_slice(&trak);
    let moov = mp4_box(b"moov", &moov_body);
    let mut init = ftyp;
    init.extend_from_slice(&moov);
    init
}

fn assert_unchanged(init: &[u8], duration: f64) {
    let patched = patch_fmp4_duration(Bytes::copy_from_slice(init), duration);
    assert_eq!(patched.as_ref(), init);
}

#[test]
fn detects_and_patches_fmp4_movie_duration() {
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");
    let moov = mp4_box(b"moov", &mvhd_box(1000, 0));
    let mut init = ftyp;
    init.extend_from_slice(&moov);

    assert!(mp4_has_moov(&init));
    assert!(!mp4_has_moov(&init[..20]));

    let patched = patch_fmp4_duration(Bytes::from(init), 125.5);
    let mvhd_payload_start = 16 + 8 + 8;
    let duration_offset = mvhd_payload_start + 16;
    let duration = u32::from_be_bytes(
        patched[duration_offset..duration_offset + 4]
            .try_into()
            .expect("duration slice"),
    );
    assert_eq!(duration, 125_500);
}

#[test]
fn patches_all_fmp4_init_duration_fields_including_edit_list() {
    let init = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );

    let patched = patch_fmp4_duration(Bytes::from(init), 125.5);

    let moov = find_box(&patched, 0, patched.len(), b"moov").expect("moov");
    let mvhd = child_box(&patched, moov, b"mvhd");
    assert_eq!(read_u32(&patched, mvhd.0 + 24), 125_500);

    let trak = child_box(&patched, moov, b"trak");
    let tkhd = child_box(&patched, trak, b"tkhd");
    assert_eq!(read_u32(&patched, tkhd.0 + 28), 125_500);

    let edts = child_box(&patched, trak, b"edts");
    let elst = child_box(&patched, edts, b"elst");
    assert_eq!(read_u32(&patched, elst.0 + 16), 125_500);
    assert_eq!(read_u32(&patched, elst.0 + 20), 0);

    let mdia = child_box(&patched, trak, b"mdia");
    let mdhd = child_box(&patched, mdia, b"mdhd");
    assert_eq!(read_u32(&patched, mdhd.0 + 24), 5_534_550);
}

#[test]
fn patches_version_1_duration_boxes() {
    let init = build_init(
        timed_box_v1(b"mvhd", 1000, 0),
        tkhd_box(1, 0),
        elst_box(1, &[(0, 0)]),
        timed_box_v1(b"mdhd", 44100, 0),
    );

    let patched = patch_fmp4_duration(Bytes::from(init), 125.5);

    let moov = find_box(&patched, 0, patched.len(), b"moov").expect("moov");
    let mvhd = child_box(&patched, moov, b"mvhd");
    assert_eq!(read_u64(&patched, mvhd.0 + 32), 125_500);

    let trak = child_box(&patched, moov, b"trak");
    let tkhd = child_box(&patched, trak, b"tkhd");
    assert_eq!(read_u64(&patched, tkhd.0 + 36), 125_500);

    let edts = child_box(&patched, trak, b"edts");
    let elst = child_box(&patched, edts, b"elst");
    assert_eq!(read_u64(&patched, elst.0 + 16), 125_500);

    let mdia = child_box(&patched, trak, b"mdia");
    let mdhd = child_box(&patched, mdia, b"mdhd");
    assert_eq!(read_u64(&patched, mdhd.0 + 32), 5_534_550);
}

#[test]
fn keeps_partially_filled_metadata_unchanged() {
    let init = build_init(
        mvhd_box(1000, 1000),
        tkhd_box(0, 1000),
        elst_box(0, &[(500, -1), (0, 0)]),
        mdhd_box_v0(44100, 44100),
    );

    assert_unchanged(&init, 125.5);
}

#[test]
fn all_or_nothing_rejects_any_nonzero_duration_field() {
    let cases = [
        build_init(
            mvhd_box(1000, 1000),
            tkhd_box(0, 0),
            elst_box(0, &[(0, 0)]),
            mdhd_box_v0(44100, 0),
        ),
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(0, 1000),
            elst_box(0, &[(0, 0)]),
            mdhd_box_v0(44100, 0),
        ),
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(0, 0),
            elst_box(0, &[(1000, 0)]),
            mdhd_box_v0(44100, 0),
        ),
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(0, 0),
            elst_box(0, &[(0, 0)]),
            mdhd_box_v0(44100, 44100),
        ),
        build_init(
            timed_box_v1(b"mvhd", 1000, 0),
            tkhd_box(1, 0),
            elst_box(1, &[(0, 0)]),
            timed_box_v1(b"mdhd", 44100, 100),
        ),
    ];

    for init in cases {
        assert_unchanged(&init, 125.5);
    }
}

#[test]
fn patches_empty_and_playable_edits_keeping_empty_edit() {
    let init = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(500, -1), (0, 0)]),
        mdhd_box_v0(44100, 0),
    );

    let patched = patch_fmp4_duration(Bytes::from(init), 125.5);

    let moov = find_box(&patched, 0, patched.len(), b"moov").expect("moov");
    let mvhd = child_box(&patched, moov, b"mvhd");
    assert_eq!(read_u32(&patched, mvhd.0 + 24), 125_500);
    let trak = child_box(&patched, moov, b"trak");
    let tkhd = child_box(&patched, trak, b"tkhd");
    assert_eq!(read_u32(&patched, tkhd.0 + 28), 125_500);
    let edts = child_box(&patched, trak, b"edts");
    let elst = child_box(&patched, edts, b"elst");
    assert_eq!(read_u32(&patched, elst.0 + 16), 500);
    assert_eq!(read_u32(&patched, elst.0 + 20), u32::MAX);
    assert_eq!(read_u32(&patched, elst.0 + 28), 125_500);
    assert_eq!(read_u32(&patched, elst.0 + 32), 0);
    let mdia = child_box(&patched, trak, b"mdia");
    let mdhd = child_box(&patched, mdia, b"mdhd");
    assert_eq!(read_u32(&patched, mdhd.0 + 24), 5_534_550);
}

#[test]
fn patches_empty_and_playable_edits_v1_keeping_empty_edit() {
    let init = build_init(
        timed_box_v1(b"mvhd", 1000, 0),
        tkhd_box(1, 0),
        elst_box(1, &[(500, -1), (0, 0)]),
        timed_box_v1(b"mdhd", 44100, 0),
    );

    let patched = patch_fmp4_duration(Bytes::from(init), 125.5);

    let moov = find_box(&patched, 0, patched.len(), b"moov").expect("moov");
    let mvhd = child_box(&patched, moov, b"mvhd");
    assert_eq!(read_u64(&patched, mvhd.0 + 32), 125_500);
    let trak = child_box(&patched, moov, b"trak");
    let tkhd = child_box(&patched, trak, b"tkhd");
    assert_eq!(read_u64(&patched, tkhd.0 + 36), 125_500);
    let edts = child_box(&patched, trak, b"edts");
    let elst = child_box(&patched, edts, b"elst");
    assert_eq!(read_u64(&patched, elst.0 + 16), 500);
    assert_eq!(read_u64(&patched, elst.0 + 24), u64::MAX);
    assert_eq!(read_u64(&patched, elst.0 + 36), 125_500);
    assert_eq!(read_u64(&patched, elst.0 + 44), 0);
    let mdia = child_box(&patched, trak, b"mdia");
    let mdhd = child_box(&patched, mdia, b"mdhd");
    assert_eq!(read_u64(&patched, mdhd.0 + 32), 5_534_550);
}

#[test]
fn rejects_multiple_or_missing_playable_edits() {
    let multiple = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0), (0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&multiple, 125.5);

    let none_playable = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(500, -1)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&none_playable, 125.5);
}

#[test]
fn rejects_unsupported_box_versions() {
    let cases = [
        build_init(
            timed_box(b"mvhd", 2, 1000, 0),
            tkhd_box(0, 0),
            elst_box(0, &[(0, 0)]),
            mdhd_box_v0(44100, 0),
        ),
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(2, 0),
            elst_box(0, &[(0, 0)]),
            mdhd_box_v0(44100, 0),
        ),
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(0, 0),
            elst_box(0, &[(0, 0)]),
            timed_box(b"mdhd", 2, 44100, 0),
        ),
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(0, 0),
            elst_box(2, &[(0, 0)]),
            mdhd_box_v0(44100, 0),
        ),
    ];

    for init in cases {
        assert_unchanged(&init, 125.5);
    }
}

#[test]
fn rejects_overflow_and_invalid_duration_or_timescale() {
    let v0_init = || {
        build_init(
            mvhd_box(1000, 0),
            tkhd_box(0, 0),
            elst_box(0, &[(0, 0)]),
            mdhd_box_v0(44100, 0),
        )
    };
    for duration in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -1.0,
        5_000_000.0,
        1e308,
    ] {
        assert_unchanged(&v0_init(), duration);
    }

    let large_timescale = build_init(
        mvhd_box(u32::MAX, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&large_timescale, 125.5);

    let mdhd_overflow = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&mdhd_overflow, 100_000.0);

    let zero_timescale = build_init(
        mvhd_box(0, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&zero_timescale, 125.5);

    let v1_overflow = build_init(
        timed_box_v1(b"mvhd", 1000, 0),
        tkhd_box(1, 0),
        elst_box(1, &[(0, 0)]),
        timed_box_v1(b"mdhd", 1000, 0),
    );
    assert_unchanged(&v1_overflow, 1e17);
}

#[test]
fn rejects_malformed_or_truncated_boxes() {
    let valid = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );

    let truncated = &valid[..valid.len() - 5];
    assert!(!mp4_has_moov(truncated));
    assert_unchanged(truncated, 125.5);

    let mut trailing = valid.clone();
    trailing.extend_from_slice(&[0, 0, 0]);
    assert_unchanged(&trailing, 125.5);

    // ftyp (16 bytes) + moov header (8 bytes) -> mvhd size field at offset 24.
    let mut bad_child_size = valid.clone();
    bad_child_size[24..28].copy_from_slice(&4u32.to_be_bytes());
    assert_unchanged(&bad_child_size, 125.5);

    let truncated_mvhd = build_init(
        mp4_box(b"mvhd", &[0u8; 12]),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&truncated_mvhd, 125.5);

    let mut bad_elst_payload = Vec::new();
    bad_elst_payload.extend_from_slice(&[0, 0, 0, 0]);
    bad_elst_payload.extend_from_slice(&2u32.to_be_bytes());
    bad_elst_payload.extend_from_slice(&[0u8; 12]);
    let truncated_elst = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        mp4_box(b"elst", &bad_elst_payload),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&truncated_elst, 125.5);

    let invalid_media_time = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, -2)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&invalid_media_time, 125.5);
}

#[test]
fn traverses_and_patches_largesize_and_to_end_boxes() {
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");

    let mvhd_payload = timed_box_payload(0, 1000, 0);
    let mut moov_payload = mp4_box_largesize(b"mvhd", &mvhd_payload);
    moov_payload.extend_from_slice(&mp4_box_largesize(b"mdhd", &mvhd_payload));
    let mut large_init = ftyp.clone();
    large_init.extend_from_slice(&mp4_box_largesize(b"moov", &moov_payload));

    assert!(mp4_has_moov(&large_init));
    let patched = patch_fmp4_duration(Bytes::from(large_init), 125.5);
    let moov = find_box(&patched, 0, patched.len(), b"moov").expect("moov");
    let mvhd = child_box(&patched, moov, b"mvhd");
    let (mvhd_header, _) = box_layout(&patched, mvhd.0).expect("mvhd layout");
    assert_eq!(mvhd_header, 16);
    assert_eq!(read_u32(&patched, mvhd.0 + 16 + 16), 125_500);

    let mut to_end_payload = mp4_box_to_end(b"mvhd", &mvhd_payload);
    to_end_payload.shrink_to_fit();
    let mut to_end_init = ftyp.clone();
    to_end_init.extend_from_slice(&mp4_box_to_end(b"moov", &to_end_payload));

    assert!(mp4_has_moov(&to_end_init));
    let patched = patch_fmp4_duration(Bytes::from(to_end_init), 125.5);
    let moov = find_box(&patched, 0, patched.len(), b"moov").expect("moov");
    let mvhd = child_box(&patched, moov, b"mvhd");
    assert_eq!(read_u32(&patched, mvhd.0 + 24), 125_500);
}

fn collect_chunks(chunks: &[&[u8]]) -> (Vec<u8>, Mp4InitStatus, usize) {
    let mut buffer = Vec::new();
    for (index, chunk) in chunks.iter().enumerate() {
        buffer.extend_from_slice(chunk);
        let status = mp4_init_status(&buffer);
        if status != Mp4InitStatus::NeedMore {
            return (buffer, status, index + 1);
        }
    }
    let status = mp4_init_status(&buffer);
    (buffer, status, chunks.len())
}

#[test]
fn collects_init_when_moov_spans_chunks() {
    let init = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    let ftyp_len = 16;
    let split = ftyp_len + 20;
    let more_split = split + 30;

    let (buffer, status, used) = collect_chunks(&[
        &init[..ftyp_len],
        &init[ftyp_len..split],
        &init[split..more_split],
        &init[more_split..],
        b"unused",
    ]);
    assert_eq!(status, Mp4InitStatus::Ready);
    assert_eq!(used, 4);
    assert_eq!(buffer, init);

    let (buffer, status, used) = collect_chunks(&[&init[..split], &init[split..], b"unused"]);
    assert_eq!(status, Mp4InitStatus::Ready);
    assert_eq!(used, 2);
    assert_eq!(buffer, init);
}

#[test]
fn stops_init_collection_at_media_boxes_without_moov() {
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");
    let styp = mp4_box(b"styp", b"msdh\0\0\0\0");
    let moof = mp4_box(b"moof", &[0u8; 8]);

    let (buffer, status, used) = collect_chunks(&[&ftyp, &styp, &moof]);
    assert_eq!(status, Mp4InitStatus::Stop);
    assert_eq!(used, 2);
    let mut expected = ftyp.clone();
    expected.extend_from_slice(&styp);
    assert_eq!(buffer, expected);

    let (buffer, status, used) = collect_chunks(&[&ftyp, &styp[..12], &moof]);
    assert_eq!(status, Mp4InitStatus::Stop);
    assert_eq!(used, 2);
    let mut expected = ftyp.clone();
    expected.extend_from_slice(&styp[..12]);
    assert_eq!(buffer, expected);

    let mut invalid = ftyp.clone();
    invalid.extend_from_slice(&4u32.to_be_bytes());
    invalid.extend_from_slice(b"free");
    let (_, status, used) = collect_chunks(&[&ftyp, &invalid[ftyp.len()..], &moof]);
    assert_eq!(status, Mp4InitStatus::Stop);
    assert_eq!(used, 2);
}

#[test]
fn does_not_stop_init_collection_for_regular_prefix_boxes() {
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");
    let free = mp4_box(b"free", &[0u8; 8]);

    let (_, status, used) = collect_chunks(&[&ftyp, &free]);
    assert_eq!(status, Mp4InitStatus::NeedMore);
    assert_eq!(used, 2);

    let moov = mp4_box(b"moov", &mvhd_box(1000, 0));
    let (_, status, _) = collect_chunks(&[&ftyp, &free, &moov]);
    assert_eq!(status, Mp4InitStatus::Ready);
}

#[test]
fn skips_non_ftyp_or_zero_duration_payloads() {
    let mp3 = Bytes::from_static(b"ID3\x04\x00\x00\x00\x00\x00\x00");
    assert_eq!(patch_fmp4_duration(mp3.clone(), 125.0), mp3);

    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0");
    let patched = patch_fmp4_duration(Bytes::from(ftyp.clone()), 125.0);
    assert_eq!(patched.as_ref(), ftyp.as_slice());

    let valid = build_init(
        mvhd_box(1000, 0),
        tkhd_box(0, 0),
        elst_box(0, &[(0, 0)]),
        mdhd_box_v0(44100, 0),
    );
    assert_unchanged(&valid, 0.0);
}
