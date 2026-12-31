use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

use id3::{
    Content, Tag, TagLike, Version,
    frame::{ExtendedText, Frame},
};

fn set_txxx(tag: &mut Tag, key: &str, value: &str) {
    tag.remove_extended_text(Some(key), None);
    tag.add_frame(Frame::with_content(
        "TXXX",
        Content::ExtendedText(ExtendedText {
            description: key.to_string(),
            value: value.to_string(),
        }),
    ));
}

pub fn append_bytes(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    file.write_all(bytes)
        .unwrap_or_else(|e| panic!("append {}: {e}", path.display()));
}

pub fn write_track(path: &Path, id: i64, artist: &str, title: &str, audio: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create music dir");
    }
    fs::write(path, b"").expect("create audio placeholder");
    let mut tag = Tag::new();
    tag.set_title(title);
    tag.set_artist(artist);
    set_txxx(&mut tag, "vortex-track-id", &id.to_string());
    set_txxx(&mut tag, "vortex-platform", "soundcloud");
    tag.write_to_path(path, Version::Id3v23)
        .expect("write track tags");
    append_bytes(path, audio);
}

#[allow(dead_code)] // Used by the e2e binary only.
pub fn write_artist_track(path: &Path, id: i64, title: &str, audio: &[u8]) {
    write_track(path, id, "Artist", title, audio);
}
