use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::library::sync::model::{
    ConflictDto, ConflictReason, LibraryManifest, ManifestEntry, Resolution, SyncPlanDto,
    Tombstone, clock_relation,
};

#[derive(Clone, Debug)]
pub struct DeleteAction {
    pub key: String,
    pub deleted_at: u64,
}

#[derive(Clone, Debug)]
pub enum SideState {
    Missing,
    Deleted { deleted_at: u64 },
    Present(ManifestEntry),
}

impl SideState {
    fn entry(&self) -> Option<&ManifestEntry> {
        match self {
            Self::Present(e) => Some(e),
            _ => None,
        }
    }
}

pub struct SyncPlan {
    pub peer_id: String,
    pub peer_name: String,
    pub relation: String,
    pub has_base: bool,
    pub local_tracks: usize,
    pub remote_tracks: usize,
    pub to_local_write: Vec<ManifestEntry>,
    pub to_local_delete: Vec<DeleteAction>,
    pub to_remote_write: Vec<ManifestEntry>,
    pub to_remote_delete: Vec<DeleteAction>,
    pub conflicts: Vec<ConflictDto>,
    pub skipped_keys: HashSet<String>,
    pub remote_clock: crate::library::sync::model::VectorClock,
}

impl SyncPlan {
    pub fn to_dto(&self) -> SyncPlanDto {
        SyncPlanDto {
            peer_id: self.peer_id.clone(),
            peer_name: self.peer_name.clone(),
            relation: self.relation.clone(),
            has_base: self.has_base,
            local_tracks: self.local_tracks,
            remote_tracks: self.remote_tracks,
            to_local_write: self.to_local_write.len(),
            to_local_delete: self.to_local_delete.len(),
            to_remote_write: self.to_remote_write.len(),
            to_remote_delete: self.to_remote_delete.len(),
            conflicts: self.conflicts.clone(),
        }
    }
}

fn side_state(manifest: Option<&LibraryManifest>, key: &str) -> SideState {
    let Some(m) = manifest else {
        return SideState::Missing;
    };
    if let Some(entry) = m.entries.get(key) {
        return SideState::Present(entry.clone());
    }
    if let Some(tomb) = m.tombstones.get(key) {
        return SideState::Deleted {
            deleted_at: tomb.deleted_at,
        };
    }
    SideState::Missing
}

fn same_state(a: &SideState, b: &SideState) -> bool {
    match (a, b) {
        (SideState::Present(x), SideState::Present(y)) => x.equivalent(y),
        (SideState::Present(_), _) | (_, SideState::Present(_)) => false,
        // Both sides agree the track is absent; whether a tombstone is present
        // does not change the resulting library state.
        _ => true,
    }
}

fn entry_for_dto(state: &SideState) -> Option<ManifestEntry> {
    state.entry().cloned()
}

fn describe_conflict(
    key: &str,
    local: &SideState,
    remote: &SideState,
    base: &SideState,
) -> ConflictDto {
    let reason = match (local.entry(), remote.entry()) {
        (Some(_), Some(_)) => {
            if matches!(base, SideState::Present(_)) {
                ConflictReason::BothModified
            } else {
                ConflictReason::BothAdded
            }
        }
        (Some(_), None) => ConflictReason::ModifyVsDelete,
        (None, Some(_)) => ConflictReason::DeleteVsModify,
        (None, None) => ConflictReason::BothModified,
    };
    let sample = local.entry().or_else(|| remote.entry());
    ConflictDto {
        key: key.to_string(),
        artist: sample.map(|e| e.artist.clone()).unwrap_or_default(),
        title: sample.map(|e| e.title.clone()).unwrap_or_default(),
        reason,
        local: entry_for_dto(local),
        remote: entry_for_dto(remote),
    }
}

fn apply_remote_to_local(state: &SideState, key: &str, now: u64, plan: &mut SyncPlan) {
    match state {
        SideState::Present(entry) => plan.to_local_write.push(entry.clone()),
        SideState::Deleted { deleted_at } => plan.to_local_delete.push(DeleteAction {
            key: key.to_string(),
            deleted_at: *deleted_at,
        }),
        SideState::Missing => plan.to_local_delete.push(DeleteAction {
            key: key.to_string(),
            deleted_at: now,
        }),
    }
}

fn apply_local_to_remote(state: &SideState, key: &str, now: u64, plan: &mut SyncPlan) {
    match state {
        SideState::Present(entry) => plan.to_remote_write.push(entry.clone()),
        SideState::Deleted { deleted_at } => plan.to_remote_delete.push(DeleteAction {
            key: key.to_string(),
            deleted_at: *deleted_at,
        }),
        SideState::Missing => plan.to_remote_delete.push(DeleteAction {
            key: key.to_string(),
            deleted_at: now,
        }),
    }
}

pub fn compute_plan(
    peer_id: &str,
    peer_name: &str,
    base: Option<&LibraryManifest>,
    local: &LibraryManifest,
    remote: &LibraryManifest,
    resolutions: &BTreeMap<String, Resolution>,
    now: u64,
) -> SyncPlan {
    let mut keys: BTreeSet<String> = BTreeSet::new();
    if let Some(b) = base {
        keys.extend(b.entries.keys().cloned());
        keys.extend(b.tombstones.keys().cloned());
    }
    keys.extend(local.entries.keys().cloned());
    keys.extend(local.tombstones.keys().cloned());
    keys.extend(remote.entries.keys().cloned());
    keys.extend(remote.tombstones.keys().cloned());

    let relation = clock_relation(&local.clock, &remote.clock).to_string();

    let mut plan = SyncPlan {
        peer_id: peer_id.to_string(),
        peer_name: peer_name.to_string(),
        relation,
        has_base: base.is_some(),
        local_tracks: local.entries.len(),
        remote_tracks: remote.entries.len(),
        to_local_write: Vec::new(),
        to_local_delete: Vec::new(),
        to_remote_write: Vec::new(),
        to_remote_delete: Vec::new(),
        conflicts: Vec::new(),
        skipped_keys: HashSet::new(),
        remote_clock: remote.clock.clone(),
    };

    for key in keys {
        let l = side_state(Some(local), &key);
        let r = side_state(Some(remote), &key);
        let b = side_state(base, &key);

        if same_state(&l, &r) {
            continue;
        }

        if same_state(&l, &b) {
            // Only remote changed.
            apply_remote_to_local(&r, &key, now, &mut plan);
            continue;
        }

        if same_state(&r, &b) {
            // Only local changed.
            apply_local_to_remote(&l, &key, now, &mut plan);
            continue;
        }

        // Both sides changed relative to the common base (or diverged without a base).
        match resolutions.get(&key) {
            Some(Resolution::Local) => {
                apply_local_to_remote(&l, &key, now, &mut plan);
            }
            Some(Resolution::Remote) => {
                apply_remote_to_local(&r, &key, now, &mut plan);
            }
            Some(Resolution::Skip) => {
                plan.skipped_keys.insert(key);
            }
            None => {
                plan.conflicts.push(describe_conflict(&key, &l, &r, &b));
            }
        }
    }

    plan
}

/// Builds the manifest for the remote side after applying `to_remote_*` actions,
/// preserving the remote device identity and clock merge.
pub fn build_peer_manifest_after_actions(
    remote: &LibraryManifest,
    to_remote_write: &[ManifestEntry],
    to_remote_delete: &[DeleteAction],
    merged_clock: crate::library::sync::model::VectorClock,
    now: u64,
) -> LibraryManifest {
    let mut out = remote.clone();
    for entry in to_remote_write {
        out.tombstones.remove(&entry.key);
        out.entries.insert(entry.key.clone(), entry.clone());
    }
    for action in to_remote_delete {
        out.entries.remove(&action.key);
        out.tombstones.insert(
            action.key.clone(),
            Tombstone {
                key: action.key.clone(),
                deleted_at: action.deleted_at,
            },
        );
    }
    out.clock = merged_clock;
    out.updated_at = now;
    out
}

pub fn restore_base_for_skipped(
    new_base: &mut LibraryManifest,
    old_base: Option<&LibraryManifest>,
    skipped: &HashSet<String>,
) {
    for key in skipped {
        new_base.entries.remove(key);
        new_base.tombstones.remove(key);
        if let Some(old) = old_base {
            if let Some(entry) = old.entries.get(key) {
                new_base.entries.insert(key.clone(), entry.clone());
            } else if let Some(tomb) = old.tombstones.get(key) {
                new_base.tombstones.insert(key.clone(), tomb.clone());
            }
        }
    }
}

pub fn conflict_count(plan: &SyncPlan) -> usize {
    plan.conflicts.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::sync::model::{LibraryManifest, ManifestEntry, Tombstone, VectorClock};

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

    fn manifest(
        device: &str,
        clock: &[(&str, u64)],
        entries: Vec<ManifestEntry>,
    ) -> LibraryManifest {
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
}
