use std::{
    collections::{HashMap, HashSet},
    time::{SystemTime, UNIX_EPOCH},
};

use redb::{ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};

use crate::{
    infra::{
        DbError,
        db::{get_db, read_value, write_value},
    },
    library::sync::model::{LibraryManifest, Tombstone, VectorClock},
};

const META_TABLE: TableDefinition<u64, &str> = TableDefinition::new("library_sync_meta");
const TRACKS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("library_sync_tracks");
const TOMBS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("library_sync_tombstones");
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
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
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
    let db = get_db();
    let read_txn = db.begin_read()?;
    let mut out = HashMap::new();
    let table = match read_txn.open_table(TRACKS_TABLE) {
        Ok(t) => t,
        Err(_) => return Ok(out),
    };
    for (key, value) in table.iter()?.flatten() {
        if let Ok(state) = serde_json::from_str::<LocalTrackState>(value.value()) {
            out.insert(key.value().to_string(), state);
        }
    }
    Ok(out)
}

pub fn apply_track_state_changes(
    upserts: &HashMap<String, LocalTrackState>,
    removes: &HashSet<String>,
) -> Result<(), DbError> {
    if upserts.is_empty() && removes.is_empty() {
        return Ok(());
    }
    let db = get_db();
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(TRACKS_TABLE)?;
        for key in removes {
            table.remove(key.as_str())?;
        }
        for (key, state) in upserts {
            let json = serde_json::to_string(state)?;
            table.insert(key.as_str(), json.as_str())?;
        }
    }
    write_txn.commit()?;
    Ok(())
}

pub fn load_tombstones() -> Result<HashMap<String, Tombstone>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let mut out = HashMap::new();
    let table = match read_txn.open_table(TOMBS_TABLE) {
        Ok(t) => t,
        Err(_) => return Ok(out),
    };
    for (key, value) in table.iter()?.flatten() {
        if let Ok(tomb) = serde_json::from_str::<Tombstone>(value.value()) {
            out.insert(key.value().to_string(), tomb);
        }
    }
    Ok(out)
}

pub fn apply_tombstone_changes(
    upserts: &HashMap<String, Tombstone>,
    removes: &HashSet<String>,
) -> Result<(), DbError> {
    if upserts.is_empty() && removes.is_empty() {
        return Ok(());
    }
    let db = get_db();
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(TOMBS_TABLE)?;
        for key in removes {
            table.remove(key.as_str())?;
        }
        for (key, tomb) in upserts {
            let json = serde_json::to_string(tomb)?;
            table.insert(key.as_str(), json.as_str())?;
        }
    }
    write_txn.commit()?;
    Ok(())
}

pub fn load_peer(peer_id: &str) -> Result<Option<PeerState>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(PEERS_TABLE) {
        Ok(t) => t,
        Err(_) => return Ok(None),
    };
    Ok(table
        .get(peer_id)?
        .and_then(|v| serde_json::from_str::<PeerState>(v.value()).ok()))
}

pub fn save_peer(peer: &PeerState) -> Result<(), DbError> {
    let db = get_db();
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(PEERS_TABLE)?;
        let json = serde_json::to_string(peer)?;
        table.insert(peer.peer_id.as_str(), json.as_str())?;
    }
    write_txn.commit()?;
    Ok(())
}

pub fn load_peers() -> Result<Vec<PeerState>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(PEERS_TABLE) {
        Ok(t) => t,
        Err(_) => return Ok(Vec::new()),
    };
    let mut out = Vec::new();
    for (_key, value) in table.iter()?.flatten() {
        if let Ok(peer) = serde_json::from_str::<PeerState>(value.value()) {
            out.push(peer);
        }
    }
    Ok(out)
}
