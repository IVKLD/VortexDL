use std::{
    fs,
    path::PathBuf,
    sync::{LazyLock, OnceLock},
};

use redb::{Database, ReadableDatabase, ReadableTable};

mod cache;
mod json;
mod settings;
mod stats;

pub use cache::{CachedTrack, TrackCacheReader, TrackCacheRepo};
pub use json::{
    apply_json_changes, load_json_by_key, load_json_map, load_json_values, save_json_by_key,
};
pub use settings::SettingsRepo;
pub use stats::{DeletedTrackRecord, PersistentStats, StatsRepo};

use crate::infra::{APP_DIR, DB_NAME, DbError, DbInitError};

static DB_FILE_PATH: LazyLock<PathBuf> = LazyLock::new(|| {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
        .join(DB_NAME)
});

static DB: OnceLock<Database> = OnceLock::new();

pub fn get_db() -> &'static Database {
    DB.get()
        .expect("Database not initialized. Call db::init() first.")
}

pub fn init() -> Result<(), DbInitError> {
    if let Some(parent) = DB_FILE_PATH.parent() {
        fs::create_dir_all(parent)?;
    }

    let db = Database::create(&*DB_FILE_PATH)?;
    DB.set(db).map_err(|_| DbInitError::AlreadyInitialized)?;

    Ok(())
}

pub fn read_value<T: serde::de::DeserializeOwned>(
    table_def: redb::TableDefinition<u64, &str>,
) -> Result<Option<T>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(table_def) {
        Ok(t) => t,
        Err(_) => return Ok(None),
    };
    let Some(data) = table.get(0)? else {
        return Ok(None);
    };
    Ok(serde_json::from_str(data.value()).ok())
}

pub fn write_value<T: serde::Serialize>(
    table_def: redb::TableDefinition<u64, &str>,
    value: &T,
) -> Result<(), DbError> {
    let db = get_db();
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(table_def)?;
        let json = serde_json::to_string(value)?;
        table.insert(0, json.as_str())?;
    }
    write_txn.commit()?;
    Ok(())
}
