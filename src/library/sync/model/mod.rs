use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

mod dto;
mod host_key;
mod known_host_line;
pub use dto::*;
pub use host_key::HostKey;
pub use known_host_line::KnownHostLine;

pub type VectorClock = BTreeMap<String, u64>;

pub const MANIFEST_VERSION: u32 = 1;
pub const DEFAULT_SSH_PORT: u16 = 22;

pub fn default_ssh_port() -> u16 {
    DEFAULT_SSH_PORT
}

fn default_version() -> u32 {
    MANIFEST_VERSION
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub key: String,
    pub artist: String,
    pub title: String,
    pub rel_path: String,
    pub size: u64,
    pub updated_at: u64,
}

impl ManifestEntry {
    /// Two entries describe the same track content without relying on content hashes:
    /// source id key + canonical relative path + file size.
    pub fn equivalent(&self, other: &ManifestEntry) -> bool {
        self.key == other.key
            && self.rel_path == other.rel_path
            && self.size == other.size
            && self.artist == other.artist
            && self.title == other.title
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Tombstone {
    pub key: String,
    pub deleted_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LibraryManifest {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub clock: VectorClock,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub entries: BTreeMap<String, ManifestEntry>,
    #[serde(default)]
    pub tombstones: BTreeMap<String, Tombstone>,
}

impl Default for LibraryManifest {
    fn default() -> Self {
        Self {
            version: MANIFEST_VERSION,
            device_id: String::new(),
            device_name: String::new(),
            clock: VectorClock::new(),
            updated_at: 0,
            entries: BTreeMap::new(),
            tombstones: BTreeMap::new(),
        }
    }
}

fn clock_keys<'a>(a: &'a VectorClock, b: &'a VectorClock) -> BTreeSet<&'a String> {
    a.keys().chain(b.keys()).collect()
}

pub fn clock_dominates(a: &VectorClock, b: &VectorClock) -> bool {
    let mut greater = false;
    for key in clock_keys(a, b) {
        let av = a.get(key).copied().unwrap_or(0);
        let bv = b.get(key).copied().unwrap_or(0);
        if av < bv {
            return false;
        }
        if av > bv {
            greater = true;
        }
    }
    greater
}

pub fn clock_equal(a: &VectorClock, b: &VectorClock) -> bool {
    clock_keys(a, b)
        .into_iter()
        .all(|k| a.get(k).copied().unwrap_or(0) == b.get(k).copied().unwrap_or(0))
}

pub fn merge_clock(a: &VectorClock, b: &VectorClock) -> VectorClock {
    let mut out = a.clone();
    for (device, value) in b {
        let entry = out.entry(device.clone()).or_insert(0);
        if *value > *entry {
            *entry = *value;
        }
    }
    out
}

/// Causal relation of `local` relative to `remote`:
/// `localNewer`, `remoteNewer`, `same` or `diverged`.
pub fn clock_relation(local: &VectorClock, remote: &VectorClock) -> &'static str {
    if clock_equal(local, remote) {
        return "same";
    }
    if clock_dominates(local, remote) {
        return "localNewer";
    }
    if clock_dominates(remote, local) {
        return "remoteNewer";
    }
    "diverged"
}

pub fn track_key_from_metadata(metadata: &crate::domain::TrackMetadata) -> Option<String> {
    if metadata.id <= 0 {
        return None;
    }
    match metadata.platform {
        crate::domain::SourcePlatform::SoundCloud => Some(format!("soundcloud:{}", metadata.id)),
        crate::domain::SourcePlatform::YouTube => {
            // Use the actual YouTube video id from the source URL, not the internal numeric id.
            let video_id = metadata
                .source_url
                .as_deref()
                .and_then(|url| yt_audio_downloader::extract_video_id(url).ok())?;
            if video_id.is_empty() {
                None
            } else {
                Some(format!("youtube:{video_id}"))
            }
        }
        crate::domain::SourcePlatform::Local => None,
    }
}

pub fn canonical_rel_path(artist: &str, title: &str, source_path: &std::path::Path) -> String {
    let artist_dir = crate::domain::clean_filename(artist);
    let artist_dir = if artist_dir.is_empty() {
        "Unknown Artist".to_string()
    } else {
        artist_dir
    };
    let mut title_name = crate::domain::clean_filename(title);
    if title_name.is_empty() {
        title_name = "Unknown Title".to_string();
    }
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| "mp3".to_string());
    let filename = format!("{title_name}.{ext}");
    format!("{artist_dir}/{filename}")
}

pub fn disambiguate_rel_path(rel_path: &str, key: &str) -> String {
    let suffix = key.rsplit_once(':').map(|(_, id)| id).unwrap_or(key);
    match rel_path.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem} ({suffix}).{ext}"),
        None => format!("{rel_path} ({suffix})"),
    }
}

/// Validates a manifest relative path so a malicious/broken remote cannot write
/// outside the music directory.
pub fn is_safe_rel_path(rel_path: &str) -> bool {
    if rel_path.is_empty() || rel_path.starts_with('/') || rel_path.contains('\\') {
        return false;
    }
    rel_path
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..")
}
