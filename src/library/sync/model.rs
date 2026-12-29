use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub type VectorClock = BTreeMap<String, u64>;

pub const MANIFEST_VERSION: u32 = 1;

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

impl LibraryManifest {
    pub fn track_count(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum Resolution {
    Local,
    Remote,
    Skip,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ConflictReason {
    BothModified,
    BothAdded,
    DeleteVsModify,
    ModifyVsDelete,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDto {
    pub key: String,
    pub artist: String,
    pub title: String,
    pub reason: ConflictReason,
    pub local: Option<ManifestEntry>,
    pub remote: Option<ManifestEntry>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlanDto {
    pub peer_id: String,
    pub peer_name: String,
    pub relation: String,
    pub has_base: bool,
    pub local_tracks: usize,
    pub remote_tracks: usize,
    pub to_local_write: usize,
    pub to_local_delete: usize,
    pub to_remote_write: usize,
    pub to_remote_delete: usize,
    pub conflicts: Vec<ConflictDto>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutcomeDto {
    pub status: String,
    pub pulled: u64,
    pub deleted_local: u64,
    pub pushed: u64,
    pub deleted_remote: u64,
    pub conflicts: Vec<ConflictDto>,
    pub message: String,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncApplyRequest {
    #[serde(default)]
    pub resolutions: BTreeMap<String, Resolution>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySyncStatusDto {
    pub device_id: String,
    pub device_name: String,
    pub clock: VectorClock,
    pub local_tracks: usize,
    pub invalid_tracks: usize,
    pub git: GitStatusDto,
    pub peers: Vec<PeerStatusDto>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusDto {
    pub enabled: bool,
    pub remote_url: String,
    pub branch: String,
    pub repo_initialized: bool,
    pub lfs_available: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PeerStatusDto {
    pub device_id: String,
    pub name: String,
    pub kind: String,
    pub tracks: usize,
    pub relation: String,
    pub updated_at: u64,
    pub last_synced_at: u64,
}

pub fn clock_dominates(a: &VectorClock, b: &VectorClock) -> bool {
    let mut greater = false;
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for key in keys {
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
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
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
        "same"
    } else if clock_dominates(local, remote) {
        "localNewer"
    } else if clock_dominates(remote, local) {
        "remoteNewer"
    } else {
        "diverged"
    }
}

pub fn track_key_from_metadata(metadata: &crate::domain::TrackMetadata) -> Option<String> {
    if metadata.id <= 0 {
        return None;
    }
    match metadata.platform.as_str() {
        "soundcloud" => Some(format!("soundcloud:{}", metadata.id)),
        "youtube" => {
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
        _ => None,
    }
}

pub fn canonical_rel_path(
    artist: &str,
    title: &str,
    source_path: &std::path::Path,
    key: &str,
) -> String {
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
    let _ = key;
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

fn default_ssh_port() -> u16 {
    22
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyInfoDto {
    pub exists: bool,
    pub public_key: Option<String>,
    pub fingerprint: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct GenerateSshKeyRequest {
    pub regenerate: bool,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrustHostRequest {
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    pub fingerprint: String,
    #[serde(default)]
    pub replace: bool,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct GitConnectionTestRequest {
    pub remote_url: String,
    pub ssh_auth_mode: String,
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GitConnectionTestResult {
    /// ok | hostKeyRequired | hostKeyMismatch | error
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_fingerprint: Option<String>,
}
