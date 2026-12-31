use std::{fs, path::Path};

use serde_json::{Value, json};

pub fn read_manifest(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read device manifest"))
        .expect("parse device manifest")
}

pub fn write_manifest(path: &Path, manifest: &Value) {
    fs::write(
        path,
        serde_json::to_string_pretty(manifest).expect("serialize manifest"),
    )
    .expect("write device manifest");
}

pub fn bump_manifest_clock(manifest: &mut Value, key: &str, updated_at: u64) {
    let mut clock = manifest["clock"].as_object().cloned().unwrap_or_default();
    let clock_value = clock.get(key).and_then(Value::as_u64).unwrap_or(0);
    clock.insert(key.to_string(), json!(clock_value + 1));
    manifest["clock"] = Value::Object(clock);
    manifest["updatedAt"] = json!(updated_at);
}

pub fn update_manifest_entry(manifest: &mut Value, key: &str, size: u64, updated_at: u64) {
    let entry = manifest["entries"][key]
        .as_object_mut()
        .expect("manifest entry object");
    entry.insert("size".to_string(), json!(size));
    entry.insert("updatedAt".to_string(), json!(updated_at));
}
