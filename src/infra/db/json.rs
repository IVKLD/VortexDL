use std::collections::HashMap;

use redb::{ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Serialize, de::DeserializeOwned};

use crate::infra::{DbError, db::get_db};

pub fn load_json_map<V: DeserializeOwned>(
    table_def: TableDefinition<&str, &str>,
) -> Result<HashMap<String, V>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let mut out = HashMap::new();
    let table = match read_txn.open_table(table_def) {
        Ok(table) => table,
        Err(_) => return Ok(out),
    };
    for (key, value) in table.iter()?.flatten() {
        if let Ok(parsed) = serde_json::from_str::<V>(value.value()) {
            out.insert(key.value().to_string(), parsed);
        }
    }
    Ok(out)
}

pub fn load_json_values<V: DeserializeOwned>(
    table_def: TableDefinition<&str, &str>,
) -> Result<Vec<V>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let mut out = Vec::new();
    let table = match read_txn.open_table(table_def) {
        Ok(table) => table,
        Err(_) => return Ok(out),
    };
    for (_key, value) in table.iter()?.flatten() {
        if let Ok(parsed) = serde_json::from_str::<V>(value.value()) {
            out.push(parsed);
        }
    }
    Ok(out)
}

pub fn load_json_by_key<V: DeserializeOwned>(
    table_def: TableDefinition<&str, &str>,
    key: &str,
) -> Result<Option<V>, DbError> {
    let db = get_db();
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(table_def) {
        Ok(table) => table,
        Err(_) => return Ok(None),
    };
    Ok(table
        .get(key)?
        .and_then(|value| serde_json::from_str::<V>(value.value()).ok()))
}

pub fn save_json_by_key<V: Serialize>(
    table_def: TableDefinition<&str, &str>,
    key: &str,
    value: &V,
) -> Result<(), DbError> {
    let db = get_db();
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(table_def)?;
        let json = serde_json::to_string(value)?;
        table.insert(key, json.as_str())?;
    }
    write_txn.commit()?;
    Ok(())
}

pub fn apply_json_changes<'a, T, K, I, R>(
    table_def: TableDefinition<&str, &str>,
    upserts: I,
    removes: R,
) -> Result<(), DbError>
where
    T: Serialize + 'a,
    K: AsRef<str> + ?Sized + 'a,
    I: IntoIterator<Item = (&'a K, &'a T)>,
    R: IntoIterator<Item = &'a K>,
{
    let mut upserts = upserts.into_iter().peekable();
    let mut removes = removes.into_iter().peekable();
    if upserts.peek().is_none() && removes.peek().is_none() {
        return Ok(());
    }
    let db = get_db();
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(table_def)?;
        for key in removes {
            table.remove(key.as_ref())?;
        }
        for (key, value) in upserts {
            let json = serde_json::to_string(value)?;
            table.insert(key.as_ref(), json.as_str())?;
        }
    }
    write_txn.commit()?;
    Ok(())
}
