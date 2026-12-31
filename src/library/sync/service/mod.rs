mod adb;
mod adb_apply;
mod apply_plan;
mod git;
mod git_apply;
mod helpers;
mod reconcile;

use std::collections::{BTreeMap, HashMap};

use crate::{
    downloader::{OperationKind, ServerEvent},
    infra::{EventBus, hostname_or, now_ms},
    library::{
        LibraryService, LibraryTrack,
        sync::{
            error::LibrarySyncError,
            model::{
                LibraryManifest, ManifestEntry, Resolution, Tombstone, VectorClock, merge_clock,
                track_key_from_metadata,
            },
            plan::{self, SyncPlan},
            state::{self, LocalTrackState, SyncMeta},
        },
    },
    settings::SettingsManager,
};

#[derive(Clone, Debug, Default)]
pub struct ReconcileSummary {
    pub added: u64,
    pub modified: u64,
    pub removed: u64,
    pub invalid: u64,
}

impl ReconcileSummary {
    pub fn changed(&self) -> u64 {
        self.added + self.modified + self.removed
    }
}
#[derive(Clone)]
pub struct LibrarySyncService {
    library: LibraryService,
    settings: SettingsManager,
    events: EventBus,
}
struct PreparedSync {
    plan: SyncPlan,
    remote_manifest: LibraryManifest,
    base_manifest: Option<LibraryManifest>,
    peer_key: String,
    peer_name: String,
    peer_kind: String,
    merged_clock: VectorClock,
    device_id: String,
    device_name: String,
    branch: String,
    has_remote: bool,
}
struct LocalBase {
    meta: SyncMeta,
    device_name: String,
    manifest: LibraryManifest,
}
struct PeerInfo {
    key: String,
    name: String,
    kind: &'static str,
    branch: String,
    has_remote: bool,
}
impl LibrarySyncService {
    pub fn new(library: LibraryService, settings: SettingsManager, events: EventBus) -> Self {
        Self {
            library,
            settings,
            events,
        }
    }

    fn progress(
        &self,
        kind: OperationKind,
        id: &str,
        label: &str,
        phase: &str,
        done: bool,
        error: Option<String>,
    ) {
        if let Some(error) = error {
            self.events
                .publish(ServerEvent::operation_failed(kind, id, label, error));
            return;
        }
        let event = if done {
            ServerEvent::operation_finished(kind, id, label, phase, 0, None)
        } else {
            ServerEvent::operation_started(kind, id, label, phase)
        };
        self.events.publish(event);
    }

    async fn device_name(&self) -> String {
        let s = self.settings.read().await;
        if !s.library_sync.device_name.trim().is_empty() {
            return s.library_sync.device_name.trim().to_string();
        }
        hostname_or("VortexDL")
    }

    fn build_manifest(
        &self,
        meta: &SyncMeta,
        states: &HashMap<String, LocalTrackState>,
        tombstones: &HashMap<String, Tombstone>,
        device_name: &str,
    ) -> LibraryManifest {
        let mut entries = BTreeMap::new();
        for state in states.values() {
            if tombstones.contains_key(&state.key) {
                continue;
            }
            entries.insert(
                state.key.clone(),
                ManifestEntry {
                    key: state.key.clone(),
                    artist: state.artist.clone(),
                    title: state.title.clone(),
                    rel_path: state.rel_path.clone(),
                    size: state.size,
                    updated_at: state.updated_at,
                },
            );
        }
        let mut tb = BTreeMap::new();
        for tomb in tombstones.values() {
            if entries.contains_key(&tomb.key) {
                continue;
            }
            tb.insert(tomb.key.clone(), tomb.clone());
        }
        LibraryManifest {
            version: crate::library::sync::model::MANIFEST_VERSION,
            device_id: meta.device_id.clone(),
            device_name: device_name.to_string(),
            clock: meta.clock.clone(),
            updated_at: meta.updated_at,
            entries,
            tombstones: tb,
        }
    }

    async fn local_base(&self) -> Result<LocalBase, LibrarySyncError> {
        let meta = state::get_or_init_meta()?;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let device_name = self.device_name().await;
        let manifest = self.build_manifest(&meta, &states, &tombstones, &device_name);
        Ok(LocalBase {
            meta,
            device_name,
            manifest,
        })
    }

    fn assemble_prepared(
        &self,
        local: LocalBase,
        remote_manifest: LibraryManifest,
        resolutions: &BTreeMap<String, Resolution>,
        peer: PeerInfo,
    ) -> Result<PreparedSync, LibrarySyncError> {
        let base_manifest = state::load_peer(&peer.key)?.and_then(|p| p.last_manifest);
        let plan = plan::compute_plan(
            &peer.key,
            &peer.name,
            base_manifest.as_ref(),
            &local.manifest,
            &remote_manifest,
            resolutions,
            now_ms(),
        );
        let merged_clock = merge_clock(&local.manifest.clock, &remote_manifest.clock);
        Ok(PreparedSync {
            plan,
            remote_manifest,
            base_manifest,
            peer_key: peer.key,
            peer_name: peer.name,
            peer_kind: peer.kind.to_string(),
            merged_clock,
            device_id: local.meta.device_id,
            device_name: local.device_name,
            branch: peer.branch,
            has_remote: peer.has_remote,
        })
    }

    async fn local_track_map(&self) -> HashMap<String, LibraryTrack> {
        let mut map = HashMap::new();
        for track in self.library.active_tracks().await {
            if let Some(key) = track_key_from_metadata(&track.metadata) {
                map.insert(key, track);
            }
        }
        map
    }
}
