use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::library::sync::model::{
    ConflictDto, LibraryManifest, ManifestEntry, Resolution, SyncPlanDto, VectorClock,
    clock_relation,
};

mod steps;
#[cfg(test)]
mod tests;

use steps::{
    apply_local_to_remote, apply_remote_to_local, describe_conflict, same_state, side_state,
};
pub use steps::{build_peer_manifest_after_actions, restore_base_for_skipped};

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
    pub remote_clock: VectorClock,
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
