use std::collections::{HashMap, HashSet};

use super::{LibrarySyncService, ReconcileSummary, now_ms};
use crate::library::{
    LibraryTrack,
    sync::{
        error::LibrarySyncError,
        git,
        model::{
            GitStatusDto, LibrarySyncStatusDto, PeerStatusDto, Tombstone, canonical_rel_path,
            clock_relation, disambiguate_rel_path, track_key_from_metadata,
        },
        state::{self, LocalTrackState},
    },
};

impl LibrarySyncService {
    /// Compares the current in-memory library with persisted sync state and
    /// records additions/updates/deletions while advancing the local vector clock.
    pub async fn reconcile_local(&self) -> Result<ReconcileSummary, LibrarySyncError> {
        let tracks = self.library.active_tracks().await;
        let mut meta = state::get_or_init_meta()?;
        let stored_states = state::load_track_states()?;
        let stored_tombstones = state::load_tombstones()?;
        let now = now_ms();

        let mut current: Vec<(String, LibraryTrack, String)> = Vec::new();
        let mut summary = ReconcileSummary::default();
        for track in tracks {
            let Some(key) = track_key_from_metadata(&track.metadata) else {
                summary.invalid += 1;
                continue;
            };
            let rel_path =
                canonical_rel_path(&track.metadata.artist, &track.metadata.title, &track.path);
            current.push((key, track, rel_path));
        }
        current.sort_by(|a, b| a.0.cmp(&b.0));

        let mut seen_rel: HashMap<String, String> = HashMap::new();
        let mut current_keys = HashSet::new();
        let mut state_upserts: HashMap<String, LocalTrackState> = HashMap::new();
        let mut state_removes: HashSet<String> = HashSet::new();
        let mut tomb_upserts: HashMap<String, Tombstone> = HashMap::new();
        let mut tomb_removes: HashSet<String> = HashSet::new();
        let mut changes = 0u64;

        for (key, track, mut rel_path) in current {
            let lower = rel_path.to_lowercase();
            if let Some(other_key) = seen_rel.get(&lower)
                && other_key != &key
            {
                rel_path = disambiguate_rel_path(&rel_path, &key);
            }
            seen_rel.insert(rel_path.to_lowercase(), key.clone());
            current_keys.insert(key.clone());

            let local_path = track.path.to_string_lossy().into_owned();
            let existing = stored_states.get(&key);
            let needs_update = match existing {
                None => true,
                Some(st) => {
                    st.size != track.size
                        || st.mtime != track.mtime
                        || st.rel_path != rel_path
                        || st.artist != track.metadata.artist
                        || st.title != track.metadata.title
                }
            };

            if let Some(st) = existing
                && !needs_update
                && st.local_path != local_path
            {
                let mut updated = st.clone();
                updated.local_path = local_path.clone();
                state_upserts.insert(key.clone(), updated);
            }

            if needs_update {
                let updated_at = now;
                let state = LocalTrackState {
                    key: key.clone(),
                    artist: track.metadata.artist.clone(),
                    title: track.metadata.title.clone(),
                    rel_path,
                    local_path,
                    size: track.size,
                    mtime: track.mtime,
                    updated_at,
                };
                state_upserts.insert(key.clone(), state);
                if existing.is_some() {
                    summary.modified += 1;
                } else {
                    summary.added += 1;
                }
                changes += 1;
                if stored_tombstones.contains_key(&key) {
                    tomb_removes.insert(key.clone());
                }
            } else if stored_tombstones.contains_key(&key) {
                tomb_removes.insert(key.clone());
            }
        }

        for key in stored_states.keys() {
            if !current_keys.contains(key) {
                state_removes.insert(key.clone());
                tomb_upserts.insert(
                    key.clone(),
                    Tombstone {
                        key: key.clone(),
                        deleted_at: now,
                    },
                );
                summary.removed += 1;
                changes += 1;
            }
        }

        if !state_upserts.is_empty() || !state_removes.is_empty() {
            state::apply_track_state_changes(&state_upserts, &state_removes)?;
        }
        if !tomb_upserts.is_empty() || !tomb_removes.is_empty() {
            state::apply_tombstone_changes(&tomb_upserts, &tomb_removes)?;
        }
        if changes > 0 {
            *meta.clock.entry(meta.device_id.clone()).or_insert(0) += changes;
            meta.updated_at = now;
            state::save_meta(&meta)?;
        }
        Ok(summary)
    }

    pub async fn status(&self) -> Result<LibrarySyncStatusDto, LibrarySyncError> {
        let meta = state::get_or_init_meta()?;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let device_name = self.device_name().await;
        let local_manifest = self.build_manifest(&meta, &states, &tombstones, &device_name);
        let tracks = self.library.active_tracks().await;
        let invalid_tracks = tracks
            .iter()
            .filter(|t| track_key_from_metadata(&t.metadata).is_none())
            .count();
        let sync_settings = self.settings.read().await.library_sync.clone();
        let repo_initialized = git::repo_dir().join(".git").exists();

        let mut peers = Vec::new();
        let git_peer_state = state::load_peer("git").ok().flatten();
        let mut git_manifests = Vec::new();
        if repo_initialized && !sync_settings.branch.trim().is_empty() {
            git_manifests = git::read_remote_manifests(&sync_settings.branch)
                .await
                .unwrap_or_default();
        }
        for manifest in git_manifests {
            if manifest.device_id == meta.device_id || manifest.device_id.is_empty() {
                continue;
            }
            let relation = clock_relation(&local_manifest.clock, &manifest.clock).to_string();
            peers.push(PeerStatusDto {
                device_id: manifest.device_id.clone(),
                name: if manifest.device_name.is_empty() {
                    manifest.device_id.clone()
                } else {
                    manifest.device_name.clone()
                },
                kind: "git".to_string(),
                tracks: manifest.entries.len(),
                relation,
                updated_at: manifest.updated_at,
                last_synced_at: git_peer_state
                    .as_ref()
                    .map(|p| p.last_synced_at)
                    .unwrap_or(0),
            });
        }
        for peer in state::load_peers()? {
            if peer.kind != "adb" {
                continue;
            }
            let manifest = peer.last_manifest.as_ref();
            let relation = manifest
                .map(|m| clock_relation(&local_manifest.clock, &m.clock).to_string())
                .unwrap_or_else(|| "unknown".to_string());
            peers.push(PeerStatusDto {
                device_id: peer.peer_id.clone(),
                name: peer.name.clone(),
                kind: "adb".to_string(),
                tracks: manifest.map(|m| m.entries.len()).unwrap_or(0),
                relation,
                updated_at: manifest.map(|m| m.updated_at).unwrap_or(0),
                last_synced_at: peer.last_synced_at,
            });
        }

        Ok(LibrarySyncStatusDto {
            device_id: meta.device_id,
            device_name,
            clock: meta.clock,
            local_tracks: local_manifest.entries.len(),
            invalid_tracks,
            git: GitStatusDto {
                enabled: sync_settings.enabled,
                remote_url: sync_settings.remote_url.clone(),
                branch: sync_settings.branch.clone(),
                repo_initialized,
                lfs_available: git::lfs_available(),
            },
            peers,
        })
    }
}
