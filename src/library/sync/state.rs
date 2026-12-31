use std::collections::HashMap;

use redb::TableDefinition;
use serde::{Deserialize, Serialize};

use crate::{
    infra::{
        DbError,
        db::{
            load_json_by_key, load_json_map, load_json_values, read_value, save_json_by_key,
            write_value,
        },
    },
    library::sync::model::{LibraryManifest, Tombstone, VectorClock},
};

const META_TABLE: TableDefinition<u64, &str> = TableDefinition::new("library_sync_meta");
pub(super) const TRACKS_TABLE: TableDefinition<&str, &str> =
    TableDefinition::new("library_sync_tracks");
pub(super) const TOMBS_TABLE: TableDefinition<&str, &str> =
    TableDefinition::new("library_sync_tombstones");
const PEERS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("library_sync_peers");

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncMeta {
    pub device_id: String,
    pub clock: VectorClock,
    pub updated_at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalTrackState {
    pub key: String,
    pub artist: String,
    pub title: String,
    pub rel_path: String,
    pub local_path: String,
    pub size: u64,
    pub mtime: u64,
    pub updated_at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeerState {
    pub peer_id: String,
    pub name: String,
    pub kind: String,
    pub last_manifest: Option<LibraryManifest>,
    pub last_synced_at: u64,
}

fn generate_device_id() -> String {
    if let Ok(id) = std::fs::read_to_string("/proc/sys/kernel/random/uuid") {
        let id = id.trim();
        if !id.is_empty() {
            return id.to_string();
        }
    }
    let nanos = crate::infra::now_nanos();
    format!("{nanos:x}-{:x}", std::process::id())
}

pub fn get_or_init_meta() -> Result<SyncMeta, DbError> {
    let mut meta: SyncMeta = read_value(META_TABLE)?.unwrap_or_default();
    if meta.device_id.is_empty() {
        meta.device_id = generate_device_id();
        write_value(META_TABLE, &meta)?;
    }
    Ok(meta)
}

pub fn save_meta(meta: &SyncMeta) -> Result<(), DbError> {
    write_value(META_TABLE, meta)
}

pub fn load_track_states() -> Result<HashMap<String, LocalTrackState>, DbError> {
    load_json_map(TRACKS_TABLE)
}

pub fn load_tombstones() -> Result<HashMap<String, Tombstone>, DbError> {
    load_json_map(TOMBS_TABLE)
}

pub fn load_peer(peer_id: &str) -> Result<Option<PeerState>, DbError> {
    load_json_by_key(PEERS_TABLE, peer_id)
}

pub fn save_peer(peer: &PeerState) -> Result<(), DbError> {
    save_json_by_key(PEERS_TABLE, &peer.peer_id, peer)
}

pub fn load_peers() -> Result<Vec<PeerState>, DbError> {
    load_json_values(PEERS_TABLE)
}
