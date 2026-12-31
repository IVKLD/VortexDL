use std::collections::{HashMap, HashSet};

use redb::{ReadTransaction, ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};

use crate::{
    domain::TrackMetadata,
    infra::{DbError, db::get_db},
};

const CACHE_TABLE: TableDefinition<&str, &str> = TableDefinition::new("track_cache");

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CachedTrack {
    #[serde(flatten)]
    pub metadata: TrackMetadata,
    pub created_at: u64,
    pub size: u64,
    pub mtime: u64,
}

pub struct TrackCacheRepo;

impl TrackCacheRepo {
    pub fn get_all() -> Result<HashMap<String, CachedTrack>, DbError> {
        let db = get_db();
        let read_txn = db.begin_read()?;

        let mut map = HashMap::new();
        let table = match read_txn.open_table(CACHE_TABLE) {
            Ok(t) => t,
            Err(_) => return Ok(map),
        };

        for (key, value) in table.iter()?.flatten() {
            if let Ok(cached) = serde_json::from_str::<CachedTrack>(value.value()) {
                map.insert(key.value().to_string(), cached);
            }
        }

        Ok(map)
    }

    pub fn update_batch(
        to_update: &HashMap<String, CachedTrack>,
        to_remove: &HashSet<String>,
    ) -> Result<(), DbError> {
        Self::update_batch_iter(
            to_update
                .iter()
                .map(|(path, cached)| (path.as_str(), cached)),
            to_remove.iter().map(String::as_str),
        )
    }

    /// Applies an update/delete batch without loading the whole cache table or
    /// requiring callers to allocate intermediate `HashMap`/`HashSet` copies;
    /// callers may pass iterators or vectors directly.
    pub fn update_batch_iter<'a, I, R>(to_update: I, to_remove: R) -> Result<(), DbError>
    where
        I: IntoIterator<Item = (&'a str, &'a CachedTrack)>,
        R: IntoIterator<Item = &'a str>,
    {
        let mut to_update = to_update.into_iter().peekable();
        let mut to_remove = to_remove.into_iter().peekable();
        if to_update.peek().is_none() && to_remove.peek().is_none() {
            return Ok(());
        }
        let db = get_db();
        let write_txn = db.begin_write()?;
        {
            let mut table = write_txn.open_table(CACHE_TABLE)?;
            for path in to_remove {
                table.remove(path)?;
            }
            for (path, cached) in to_update {
                let json = serde_json::to_string(cached)?;
                table.insert(path, json.as_str())?;
            }
        }
        write_txn.commit()?;
        Ok(())
    }
}

/// Read-only view of the track cache that parses entries on demand instead of
/// materializing the whole table in memory.
pub struct TrackCacheReader {
    read_txn: ReadTransaction,
}

impl TrackCacheReader {
    pub fn new() -> Result<Self, DbError> {
        let db = get_db();
        Ok(Self {
            read_txn: db.begin_read()?,
        })
    }

    pub fn get(&self, path: &str) -> Option<CachedTrack> {
        let table = self.read_txn.open_table(CACHE_TABLE).ok()?;
        let value = table.get(path).ok()??;
        serde_json::from_str(value.value()).ok()
    }

    pub fn keys(&self) -> Result<Vec<String>, DbError> {
        let mut keys = Vec::new();
        let table = match self.read_txn.open_table(CACHE_TABLE) {
            Ok(table) => table,
            Err(_) => return Ok(keys),
        };
        for (key, _) in table.iter()?.flatten() {
            keys.push(key.value().to_string());
        }
        Ok(keys)
    }
}
