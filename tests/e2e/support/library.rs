use std::{fs, path::Path};

use crate::common::tracks::write_artist_track;

pub fn write_full_library(music_dir: &Path) {
    write_artist_track(&music_dir.join("beta.mp3"), 10, "beta", b"beta-audio");
    write_artist_track(
        &music_dir.join("alpha-lower.mp3"),
        3,
        "Alpha",
        b"alpha-audio-payload-0123456789",
    );
    write_artist_track(
        &music_dir.join("alpha-upper.mp3"),
        7,
        "ALPHA",
        b"upper-audio",
    );
    write_artist_track(&music_dir.join("gamma.mp3"), 2, "gamma", b"gamma-audio");
    write_artist_track(
        &music_dir.join("active.mp3"),
        55,
        "zz Active",
        b"active-audio-bytes",
    );
    write_artist_track(
        &music_dir.join(".archive/archived.mp3"),
        55,
        "zz Archived",
        b"archived-audio-bytes-different",
    );
    fs::write(music_dir.join("loose.mp3"), [0u8, 1, 2, 3, 255, 17, 42])
        .expect("write untagged track");
}
