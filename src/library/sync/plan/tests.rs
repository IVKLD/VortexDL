use super::*;
use crate::library::sync::model::{
    ConflictReason, LibraryManifest, ManifestEntry, Tombstone, VectorClock,
};

fn entry(key: &str, size: u64, updated_at: u64) -> ManifestEntry {
    ManifestEntry {
        key: key.to_string(),
        artist: "Artist".to_string(),
        title: key.to_string(),
        rel_path: format!("Artist/{key}.mp3"),
        size,
        updated_at,
    }
}

fn manifest(device: &str, clock: &[(&str, u64)], entries: Vec<ManifestEntry>) -> LibraryManifest {
    let mut m = LibraryManifest {
        device_id: device.to_string(),
        clock: clock
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<VectorClock>(),
        ..Default::default()
    };
    for e in entries {
        m.entries.insert(e.key.clone(), e);
    }
    m
}

#[test]
fn empty_laptop_merges_without_deleting_player() {
    let local = manifest("laptop", &[("laptop", 1)], vec![entry("sc:2", 20, 100)]);
    let remote = manifest(
        "adb:player",
        &[("player", 3), ("laptop", 0)],
        vec![entry("sc:1", 10, 90)],
    );
    let plan = compute_plan(
        "adb:player",
        "player",
        None,
        &local,
        &remote,
        &BTreeMap::new(),
        120,
    );
    assert!(plan.conflicts.is_empty());
    assert_eq!(plan.to_local_write.len(), 1);
    assert_eq!(plan.to_local_write[0].key, "sc:1");
    assert_eq!(plan.to_remote_write.len(), 1);
    assert_eq!(plan.to_remote_write[0].key, "sc:2");
    assert!(plan.to_local_delete.is_empty());
    assert!(plan.to_remote_delete.is_empty());
    assert_eq!(plan.relation, "diverged");
}

#[test]
fn local_addition_pushes_only_new_track() {
    let base = manifest("git", &[("laptop", 1)], vec![entry("sc:1", 10, 100)]);
    let local = manifest(
        "laptop",
        &[("laptop", 2)],
        vec![entry("sc:1", 10, 100), entry("sc:2", 20, 110)],
    );
    let remote = manifest("desktop", &[("laptop", 1)], vec![entry("sc:1", 10, 100)]);
    let plan = compute_plan(
        "git",
        "Git",
        Some(&base),
        &local,
        &remote,
        &BTreeMap::new(),
        120,
    );
    assert!(plan.conflicts.is_empty());
    assert_eq!(plan.to_remote_write.len(), 1);
    assert_eq!(plan.to_remote_write[0].key, "sc:2");
    assert!(plan.to_local_write.is_empty());
    assert_eq!(plan.relation, "localNewer");
}

#[test]
fn delete_propagates_when_other_side_unchanged() {
    let base = manifest("git", &[("laptop", 1)], vec![entry("sc:1", 10, 100)]);
    let mut local = manifest("laptop", &[("laptop", 2)], vec![]);
    local.tombstones.insert(
        "sc:1".to_string(),
        Tombstone {
            key: "sc:1".to_string(),
            deleted_at: 110,
        },
    );
    let remote = manifest("desktop", &[("laptop", 1)], vec![entry("sc:1", 10, 100)]);
    let plan = compute_plan(
        "git",
        "Git",
        Some(&base),
        &local,
        &remote,
        &BTreeMap::new(),
        120,
    );
    assert!(plan.conflicts.is_empty());
    assert_eq!(plan.to_remote_delete.len(), 1);
    assert_eq!(plan.to_remote_delete[0].key, "sc:1");
    assert!(!plan.skipped_keys.contains("sc:1"));
}

#[test]
fn delete_vs_modify_requires_resolution() {
    let base = manifest("git", &[("laptop", 1)], vec![entry("sc:1", 10, 100)]);
    let mut local = manifest("laptop", &[("laptop", 2)], vec![]);
    local.tombstones.insert(
        "sc:1".to_string(),
        Tombstone {
            key: "sc:1".to_string(),
            deleted_at: 110,
        },
    );
    let remote = manifest("desktop", &[("laptop", 1)], vec![entry("sc:1", 11, 105)]);

    let plan = compute_plan(
        "git",
        "Git",
        Some(&base),
        &local,
        &remote,
        &BTreeMap::new(),
        120,
    );
    assert_eq!(plan.conflicts.len(), 1);
    assert_eq!(plan.conflicts[0].key, "sc:1");
    assert!(matches!(
        plan.conflicts[0].reason,
        ConflictReason::DeleteVsModify
    ));
    assert!(plan.to_local_write.is_empty());
    assert!(plan.to_remote_delete.is_empty());

    let mut keep_remote = BTreeMap::new();
    keep_remote.insert("sc:1".to_string(), Resolution::Remote);
    let plan = compute_plan(
        "git",
        "Git",
        Some(&base),
        &local,
        &remote,
        &keep_remote,
        120,
    );
    assert!(plan.conflicts.is_empty());
    assert_eq!(plan.to_local_write.len(), 1);
    assert_eq!(plan.to_local_write[0].size, 11);

    let mut skip = BTreeMap::new();
    skip.insert("sc:1".to_string(), Resolution::Skip);
    let plan = compute_plan("git", "Git", Some(&base), &local, &remote, &skip, 120);
    assert!(plan.conflicts.is_empty());
    assert!(plan.skipped_keys.contains("sc:1"));
}
