use std::collections::HashSet;

use super::{DeleteAction, SideState, SyncPlan};
use crate::library::sync::model::{
    ConflictDto, ConflictReason, LibraryManifest, ManifestEntry, Tombstone,
};

pub(super) fn side_state(manifest: Option<&LibraryManifest>, key: &str) -> SideState {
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

pub(super) fn same_state(a: &SideState, b: &SideState) -> bool {
    match (a, b) {
        (SideState::Present(x), SideState::Present(y)) => x.equivalent(y),
        (SideState::Present(_), _) | (_, SideState::Present(_)) => false,
        // Both sides agree the track is absent; whether a tombstone is present
        // does not change the resulting library state.
        _ => true,
    }
}

pub(super) fn describe_conflict(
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
        local: local.entry().cloned(),
        remote: remote.entry().cloned(),
    }
}

pub(super) fn apply_remote_to_local(state: &SideState, key: &str, now: u64, plan: &mut SyncPlan) {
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

pub(super) fn apply_local_to_remote(state: &SideState, key: &str, now: u64, plan: &mut SyncPlan) {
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
