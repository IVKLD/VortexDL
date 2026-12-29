use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    devices::{adb, files},
    downloader::{OperationProgress, ServerEvent},
    infra::{EventBus, FileService, system_time_to_secs},
    library::{
        LibraryService, LibraryTrack,
        sync::{
            error::LibrarySyncError,
            git,
            model::{
                GitStatusDto, LibraryManifest, LibrarySyncStatusDto, ManifestEntry, PeerStatusDto,
                Resolution, SyncApplyRequest, SyncOutcomeDto, SyncPlanDto, Tombstone, VectorClock,
                canonical_rel_path, clock_relation, disambiguate_rel_path, is_safe_rel_path,
                merge_clock, track_key_from_metadata,
            },
            plan::{
                SyncPlan, build_peer_manifest_after_actions, compute_plan, restore_base_for_skipped,
            },
            state::{self, LocalTrackState, PeerState, SyncMeta},
        },
    },
    settings::SettingsManager,
};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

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

impl LibrarySyncService {
    pub fn new(library: LibraryService, settings: SettingsManager, events: EventBus) -> Self {
        Self {
            library,
            settings,
            events,
        }
    }

    async fn progress(
        &self,
        id: &str,
        label: &str,
        phase: &str,
        done: bool,
        error: Option<String>,
    ) {
        self.events.publish(ServerEvent::OperationProgress {
            operation: OperationProgress {
                id: id.to_string(),
                label: label.to_string(),
                phase: phase.to_string(),
                current: 0,
                total: None,
                done,
                error,
            },
        });
    }

    async fn device_name(&self) -> String {
        let s = self.settings.read().await;
        if !s.library_sync.device_name.trim().is_empty() {
            return s.library_sync.device_name.trim().to_string();
        }
        std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .unwrap_or_else(|_| "VortexDL".to_string())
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

    pub async fn local_manifest(&self) -> Result<LibraryManifest, LibrarySyncError> {
        let meta = state::get_or_init_meta()?;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let name = self.device_name().await;
        Ok(self.build_manifest(&meta, &states, &tombstones, &name))
    }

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
            let rel_path = canonical_rel_path(
                &track.metadata.artist,
                &track.metadata.title,
                &track.path,
                &key,
            );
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

    async fn prepare_git(
        &self,
        resolutions: &BTreeMap<String, Resolution>,
    ) -> Result<PreparedSync, LibrarySyncError> {
        let sync_settings = self.settings.read().await.library_sync.clone();
        if sync_settings.remote_url.trim().is_empty() {
            return Err(LibrarySyncError::NotConfigured);
        }
        let branch = if sync_settings.branch.trim().is_empty() {
            "main".to_string()
        } else {
            sync_settings.branch.trim().to_string()
        };
        let remote_url = sync_settings.remote_url.trim().to_string();
        self.reconcile_local().await?;

        let has_remote = git::ensure_fetched(&remote_url, &branch, &sync_settings).await?;
        let remote_manifests = if has_remote {
            git::read_remote_manifests(&branch).await?
        } else {
            Vec::new()
        };
        let meta = state::get_or_init_meta()?;
        let device_name = self.device_name().await;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let local_manifest = self.build_manifest(&meta, &states, &tombstones, &device_name);

        let other_manifests: Vec<LibraryManifest> = remote_manifests
            .into_iter()
            .filter(|m| !m.device_id.is_empty() && m.device_id != meta.device_id)
            .collect();
        let remote_manifest = merge_peer_manifests(&other_manifests);
        let base_peer = state::load_peer("git")?;
        let base_manifest = base_peer.and_then(|p| p.last_manifest);
        let now = now_ms();
        let plan = compute_plan(
            "git",
            "Git",
            base_manifest.as_ref(),
            &local_manifest,
            &remote_manifest,
            resolutions,
            now,
        );
        let merged_clock = merge_clock(&local_manifest.clock, &remote_manifest.clock);

        Ok(PreparedSync {
            plan,
            remote_manifest,
            base_manifest,
            peer_key: "git".to_string(),
            peer_name: "Git".to_string(),
            peer_kind: "git".to_string(),
            merged_clock,
            device_id: meta.device_id,
            device_name,
            branch,
            has_remote,
        })
    }

    pub async fn plan_git(&self) -> Result<SyncPlanDto, LibrarySyncError> {
        let prepared = self.prepare_git(&BTreeMap::new()).await?;
        Ok(prepared.plan.to_dto())
    }

    pub async fn apply_git(
        &self,
        request: &SyncApplyRequest,
    ) -> Result<SyncOutcomeDto, LibrarySyncError> {
        let prepared = self.prepare_git(&request.resolutions).await?;
        if !prepared.plan.conflicts.is_empty() {
            return Ok(SyncOutcomeDto {
                status: "conflicts".to_string(),
                pulled: 0,
                deleted_local: 0,
                pushed: 0,
                deleted_remote: 0,
                conflicts: prepared.plan.conflicts.clone(),
                message: "Resolve conflicts before syncing".to_string(),
            });
        }

        let op_id = "library-git-sync";
        self.progress(
            op_id,
            "Library sync (git)",
            "Applying library changes...",
            false,
            None,
        )
        .await;

        if let Err(e) = self.apply_git_inner(&prepared).await {
            self.progress(
                op_id,
                "Library sync (git)",
                &e.to_string(),
                true,
                Some(e.to_string()),
            )
            .await;
            return Err(e);
        }

        let pulled = prepared.plan.to_local_write.len() as u64;
        let deleted_local = prepared.plan.to_local_delete.len() as u64;
        let pushed = prepared.plan.to_remote_write.len() as u64;
        let deleted_remote = prepared.plan.to_remote_delete.len() as u64;
        self.progress(
            op_id,
            "Library sync (git)",
            &format!(
                "Synced: pulled {pulled}, deleted {deleted_local}, pushed {pushed}, removed {deleted_remote}"
            ),
            true,
            None,
        )
        .await;

        Ok(SyncOutcomeDto {
            status: "applied".to_string(),
            pulled,
            deleted_local,
            pushed,
            deleted_remote,
            conflicts: Vec::new(),
            message: format!(
                "Synced: pulled {pulled}, deleted {deleted_local}, pushed {pushed}, removed {deleted_remote}"
            ),
        })
    }

    async fn apply_git_inner(&self, prepared: &PreparedSync) -> Result<(), LibrarySyncError> {
        let now = now_ms();
        let local_tracks = self.local_track_map().await;

        git::checkout_remote(&prepared.branch, prepared.has_remote).await?;
        git::ensure_lfs_setup().await?;

        let (output_path, sync_settings) = {
            let settings = self.settings.read().await;
            (
                settings.downloads.output_path.clone(),
                settings.library_sync.clone(),
            )
        };
        let output_dir = PathBuf::from(output_path);
        FileService::ensure_dir(&output_dir).await?;

        let mut state_upserts: HashMap<String, LocalTrackState> = HashMap::new();
        let mut state_removes: HashSet<String> = HashSet::new();
        let mut tomb_upserts: HashMap<String, Tombstone> = HashMap::new();
        let mut tomb_removes: HashSet<String> = HashSet::new();

        // Apply remote -> local changes.
        for entry in &prepared.plan.to_local_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            let source = git::repo_dir().join("music").join(&entry.rel_path);
            if !source.exists() {
                return Err(LibrarySyncError::MissingRemoteFile(entry.rel_path.clone()));
            }
            let target = output_dir.join(&entry.rel_path);
            if let Some(existing) = local_tracks.get(&entry.key)
                && existing.path != target
            {
                let _ = FileService::remove_file_if_exists(&existing.path).await;
            }
            let (size, mtime) = copy_file_atomic(&source, &target).await?;
            state_removes.remove(&entry.key);
            tomb_removes.insert(entry.key.clone());
            state_upserts.insert(
                entry.key.clone(),
                LocalTrackState {
                    key: entry.key.clone(),
                    artist: entry.artist.clone(),
                    title: entry.title.clone(),
                    rel_path: entry.rel_path.clone(),
                    local_path: target.to_string_lossy().into_owned(),
                    size,
                    mtime,
                    updated_at: entry.updated_at,
                },
            );
        }
        for action in &prepared.plan.to_local_delete {
            if let Some(track) = local_tracks.get(&action.key) {
                let _ = self.library.remove_tracks(vec![track.metadata.id]).await;
                state_removes.insert(action.key.clone());
                tomb_upserts.insert(
                    action.key.clone(),
                    Tombstone {
                        key: action.key.clone(),
                        deleted_at: action.deleted_at,
                    },
                );
                tomb_removes.remove(&action.key);
            } else {
                state_removes.insert(action.key.clone());
                tomb_upserts.insert(
                    action.key.clone(),
                    Tombstone {
                        key: action.key.clone(),
                        deleted_at: action.deleted_at,
                    },
                );
                tomb_removes.remove(&action.key);
            }
        }

        if !state_upserts.is_empty() || !state_removes.is_empty() {
            state::apply_track_state_changes(&state_upserts, &state_removes)?;
        }
        if !tomb_upserts.is_empty() || !tomb_removes.is_empty() {
            state::apply_tombstone_changes(&tomb_upserts, &tomb_removes)?;
        }
        if !state_upserts.is_empty() || !state_removes.is_empty() || !tomb_upserts.is_empty() {
            self.library.reindex().await;
        }

        let mut meta = state::get_or_init_meta()?;
        let clock_changed = meta.clock != prepared.merged_clock;
        meta.clock = prepared.merged_clock.clone();
        if clock_changed
            || !prepared.plan.to_local_write.is_empty()
            || !prepared.plan.to_local_delete.is_empty()
        {
            meta.updated_at = now;
        }
        state::save_meta(&meta)?;

        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let new_local_manifest =
            self.build_manifest(&meta, &states, &tombstones, &prepared.device_name);

        // Apply local -> remote (git working tree + manifest) changes.
        let repo_music = git::repo_dir().join("music");
        for entry in &prepared.plan.to_remote_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            let Some(track) = local_tracks.get(&entry.key) else {
                return Err(LibrarySyncError::MissingLocalFile(entry.rel_path.clone()));
            };
            if let Some(old) = prepared.remote_manifest.entries.get(&entry.key)
                && old.rel_path != entry.rel_path
            {
                let old_path = repo_music.join(&old.rel_path);
                let _ = FileService::remove_file_if_exists(&old_path).await;
            }
            if let Some(old) = prepared
                .base_manifest
                .as_ref()
                .and_then(|b| b.entries.get(&entry.key))
                && old.rel_path != entry.rel_path
            {
                let old_path = repo_music.join(&old.rel_path);
                let _ = FileService::remove_file_if_exists(&old_path).await;
            }
            let target = repo_music.join(&entry.rel_path);
            copy_file_atomic(&track.path, &target).await?;
        }
        for action in &prepared.plan.to_remote_delete {
            let old_rel = prepared
                .remote_manifest
                .entries
                .get(&action.key)
                .or_else(|| {
                    prepared
                        .base_manifest
                        .as_ref()
                        .and_then(|b| b.entries.get(&action.key))
                })
                .map(|e| e.rel_path.clone());
            if let Some(rel) = old_rel
                && is_safe_rel_path(&rel)
            {
                let path = repo_music.join(&rel);
                let _ = FileService::remove_file_if_exists(&path).await;
            }
        }

        let devices_dir = git::repo_dir().join(".vortex").join("devices");
        std::fs::create_dir_all(&devices_dir)?;
        let manifest_path = devices_dir.join(format!("{}.json", prepared.device_id));
        std::fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&new_local_manifest)?,
        )?;

        git::commit_and_push(
            &prepared.branch,
            &format!(
                "library sync ({})",
                if prepared.device_name.is_empty() {
                    &prepared.device_id
                } else {
                    &prepared.device_name
                }
            ),
            &sync_settings,
        )
        .await?;

        // Base for the next git three-way merge is the set of peer manifests we just read.
        let mut new_base = prepared.remote_manifest.clone();
        restore_base_for_skipped(
            &mut new_base,
            prepared.base_manifest.as_ref(),
            &prepared.plan.skipped_keys,
        );
        state::save_peer(&PeerState {
            peer_id: prepared.peer_key.clone(),
            name: prepared.peer_name.clone(),
            kind: prepared.peer_kind.clone(),
            last_manifest: Some(new_base),
            last_synced_at: now,
        })?;

        Ok(())
    }

    async fn prepare_adb(
        &self,
        device: &str,
        remote_dir: &str,
        resolutions: &BTreeMap<String, Resolution>,
    ) -> Result<PreparedSync, LibrarySyncError> {
        self.reconcile_local().await?;
        let meta = state::get_or_init_meta()?;
        let device_name = self.device_name().await;
        let states = state::load_track_states()?;
        let tombstones = state::load_tombstones()?;
        let local_manifest = self.build_manifest(&meta, &states, &tombstones, &device_name);

        let remote_opt = read_device_manifest(device, remote_dir).await?;
        let mut remote_manifest = remote_opt.unwrap_or_else(|| LibraryManifest {
            device_id: format!("adb:{device}"),
            device_name: device.to_string(),
            ..Default::default()
        });
        if remote_manifest.device_id.is_empty() {
            remote_manifest.device_id = format!("adb:{device}");
        }
        if remote_manifest.device_name.is_empty() {
            remote_manifest.device_name = device.to_string();
        }

        let peer_key = format!("adb:{device}");
        let base_peer = state::load_peer(&peer_key)?;
        let base_manifest = base_peer.and_then(|p| p.last_manifest);
        let now = now_ms();
        let plan = compute_plan(
            &peer_key,
            device,
            base_manifest.as_ref(),
            &local_manifest,
            &remote_manifest,
            resolutions,
            now,
        );
        let merged_clock = merge_clock(&local_manifest.clock, &remote_manifest.clock);

        Ok(PreparedSync {
            plan,
            remote_manifest,
            base_manifest,
            peer_key,
            peer_name: device.to_string(),
            peer_kind: "adb".to_string(),
            merged_clock,
            device_id: meta.device_id,
            device_name,
            branch: String::new(),
            has_remote: false,
        })
    }

    pub async fn plan_adb(
        &self,
        device: &str,
        remote_dir: &str,
    ) -> Result<SyncPlanDto, LibrarySyncError> {
        let prepared = self
            .prepare_adb(device, remote_dir, &BTreeMap::new())
            .await?;
        Ok(prepared.plan.to_dto())
    }

    pub async fn apply_adb(
        &self,
        device: &str,
        remote_dir: &str,
        request: &SyncApplyRequest,
    ) -> Result<SyncOutcomeDto, LibrarySyncError> {
        let prepared = self
            .prepare_adb(device, remote_dir, &request.resolutions)
            .await?;
        if !prepared.plan.conflicts.is_empty() {
            return Ok(SyncOutcomeDto {
                status: "conflicts".to_string(),
                pulled: 0,
                deleted_local: 0,
                pushed: 0,
                deleted_remote: 0,
                conflicts: prepared.plan.conflicts.clone(),
                message: "Resolve conflicts before syncing".to_string(),
            });
        }

        let op_id = format!("adb-library-sync:{device}");
        let label = format!("Syncing library with {device}");
        self.progress(&op_id, &label, "Applying library changes...", false, None)
            .await;

        if let Err(e) = self.apply_adb_inner(device, remote_dir, &prepared).await {
            self.progress(&op_id, &label, &e.to_string(), true, Some(e.to_string()))
                .await;
            return Err(e);
        }

        let pulled = prepared.plan.to_local_write.len() as u64;
        let deleted_local = prepared.plan.to_local_delete.len() as u64;
        let pushed = prepared.plan.to_remote_write.len() as u64;
        let deleted_remote = prepared.plan.to_remote_delete.len() as u64;
        self.progress(
            &op_id,
            &label,
            &format!(
                "Synced: pulled {pulled}, deleted {deleted_local}, pushed {pushed}, removed {deleted_remote}"
            ),
            true,
            None,
        )
        .await;

        Ok(SyncOutcomeDto {
            status: "applied".to_string(),
            pulled,
            deleted_local,
            pushed,
            deleted_remote,
            conflicts: Vec::new(),
            message: format!(
                "Synced: pulled {pulled}, deleted {deleted_local}, pushed {pushed}, removed {deleted_remote}"
            ),
        })
    }

    async fn apply_adb_inner(
        &self,
        device: &str,
        remote_dir: &str,
        prepared: &PreparedSync,
    ) -> Result<(), LibrarySyncError> {
        let now = now_ms();
        let root = remote_dir.trim_end_matches('/').to_string();
        let local_tracks = self.local_track_map().await;
        files::ensure_dir(device, &root).await?;
        let output_dir = PathBuf::from(self.settings.read().await.downloads.output_path.clone());
        FileService::ensure_dir(&output_dir).await?;

        let mut state_upserts: HashMap<String, LocalTrackState> = HashMap::new();
        let mut state_removes: HashSet<String> = HashSet::new();
        let mut tomb_upserts: HashMap<String, Tombstone> = HashMap::new();
        let mut tomb_removes: HashSet<String> = HashSet::new();

        for entry in &prepared.plan.to_local_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            let remote = format!("{root}/{}", entry.rel_path);
            let target = output_dir.join(&entry.rel_path);
            if let Some(existing) = local_tracks.get(&entry.key)
                && existing.path != target
            {
                let _ = FileService::remove_file_if_exists(&existing.path).await;
            }
            FileService::ensure_parent_dir(&target).await?;
            let Some(target_str) = target.to_str() else {
                continue;
            };
            files::pull_atomic(device, &remote, target_str).await?;
            let (size, mtime) = fs_stats(&target).await?;
            state_removes.remove(&entry.key);
            tomb_removes.insert(entry.key.clone());
            state_upserts.insert(
                entry.key.clone(),
                LocalTrackState {
                    key: entry.key.clone(),
                    artist: entry.artist.clone(),
                    title: entry.title.clone(),
                    rel_path: entry.rel_path.clone(),
                    local_path: target.to_string_lossy().into_owned(),
                    size,
                    mtime,
                    updated_at: entry.updated_at,
                },
            );
        }
        for action in &prepared.plan.to_local_delete {
            if let Some(track) = local_tracks.get(&action.key) {
                let _ = self.library.remove_tracks(vec![track.metadata.id]).await;
            }
            state_removes.insert(action.key.clone());
            tomb_upserts.insert(
                action.key.clone(),
                Tombstone {
                    key: action.key.clone(),
                    deleted_at: action.deleted_at,
                },
            );
            tomb_removes.remove(&action.key);
        }

        if !state_upserts.is_empty() || !state_removes.is_empty() {
            state::apply_track_state_changes(&state_upserts, &state_removes)?;
        }
        if !tomb_upserts.is_empty() || !tomb_removes.is_empty() {
            state::apply_tombstone_changes(&tomb_upserts, &tomb_removes)?;
        }
        if !state_upserts.is_empty() || !state_removes.is_empty() || !tomb_upserts.is_empty() {
            self.library.reindex().await;
        }

        // Apply local -> device changes.
        let mut dirs: Vec<String> = Vec::new();
        let mut seen_dirs: HashSet<String> = HashSet::new();
        for entry in &prepared.plan.to_remote_write {
            if !is_safe_rel_path(&entry.rel_path) {
                return Err(LibrarySyncError::UnsafePath(entry.rel_path.clone()));
            }
            if let Some((parent, _)) = entry.rel_path.split_once('/') {
                let dir = format!("{root}/{parent}");
                if seen_dirs.insert(dir.clone()) {
                    dirs.push(dir);
                }
            }
        }
        if !dirs.is_empty() {
            files::ensure_dirs(device, &dirs).await?;
        }
        for entry in &prepared.plan.to_remote_write {
            let Some(track) = local_tracks.get(&entry.key) else {
                return Err(LibrarySyncError::MissingLocalFile(entry.rel_path.clone()));
            };
            let Some(local) = track.path.to_str() else {
                return Err(LibrarySyncError::MissingLocalFile(
                    track.path.to_string_lossy().into_owned(),
                ));
            };
            let remote = format!("{root}/{}", entry.rel_path);
            files::push_atomic(device, local, &remote).await?;
        }
        for action in &prepared.plan.to_remote_delete {
            let old_rel = prepared
                .remote_manifest
                .entries
                .get(&action.key)
                .or_else(|| {
                    prepared
                        .base_manifest
                        .as_ref()
                        .and_then(|b| b.entries.get(&action.key))
                })
                .map(|e| e.rel_path.clone());
            if let Some(rel) = old_rel
                && is_safe_rel_path(&rel)
            {
                let remote = format!("{root}/{rel}");
                let _ = files::delete_file(device, &remote).await;
                if let Some((parent, _)) = rel.split_once('/') {
                    let _ = files::delete_dir(device, &format!("{root}/{parent}")).await;
                }
            }
        }

        let mut meta = state::get_or_init_meta()?;
        let clock_changed = meta.clock != prepared.merged_clock;
        meta.clock = prepared.merged_clock.clone();
        if clock_changed
            || !prepared.plan.to_local_write.is_empty()
            || !prepared.plan.to_local_delete.is_empty()
        {
            meta.updated_at = now;
        }
        state::save_meta(&meta)?;

        let new_peer_manifest = build_peer_manifest_after_actions(
            &prepared.remote_manifest,
            &prepared.plan.to_remote_write,
            &prepared.plan.to_remote_delete,
            prepared.merged_clock.clone(),
            now,
        );
        write_device_manifest(device, &root, &new_peer_manifest).await?;
        files::sync_device_fs(device).await?;

        let mut new_base = new_peer_manifest;
        restore_base_for_skipped(
            &mut new_base,
            prepared.base_manifest.as_ref(),
            &prepared.plan.skipped_keys,
        );
        // The manifest read from the device was the player's old state; the new manifest
        // is the common state after this sync. Store it as the base for future merges.
        state::save_peer(&PeerState {
            peer_id: prepared.peer_key.clone(),
            name: prepared.peer_name.clone(),
            kind: prepared.peer_kind.clone(),
            last_manifest: Some(new_base),
            last_synced_at: now,
        })?;

        Ok(())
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

fn merge_peer_manifests(peers: &[LibraryManifest]) -> LibraryManifest {
    let mut merged = LibraryManifest {
        device_id: "git".to_string(),
        device_name: "Git".to_string(),
        ..Default::default()
    };
    for peer in peers {
        merged.clock = merge_clock(&merged.clock, &peer.clock);
        merged.updated_at = merged.updated_at.max(peer.updated_at);
        for (key, entry) in &peer.entries {
            let replace = match merged.entries.get(key) {
                None => true,
                Some(existing) => entry.updated_at > existing.updated_at,
            };
            if replace {
                let tomb_newer = merged
                    .tombstones
                    .get(key)
                    .is_some_and(|t| t.deleted_at > entry.updated_at);
                if !tomb_newer {
                    merged.tombstones.remove(key);
                    merged.entries.insert(key.clone(), entry.clone());
                }
            }
        }
        for (key, tomb) in &peer.tombstones {
            let entry_newer = merged
                .entries
                .get(key)
                .is_some_and(|e| e.updated_at >= tomb.deleted_at);
            if entry_newer {
                continue;
            }
            let replace = match merged.tombstones.get(key) {
                None => true,
                Some(existing) => tomb.deleted_at > existing.deleted_at,
            };
            if replace {
                merged.entries.remove(key);
                merged.tombstones.insert(key.clone(), tomb.clone());
            }
        }
    }
    merged
}

async fn copy_file_atomic(source: &Path, target: &Path) -> Result<(u64, u64), LibrarySyncError> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = PathBuf::from(format!("{}.part", target.display()));
    if let Err(e) = tokio::fs::copy(source, &tmp).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(LibrarySyncError::Io(e));
    }
    if let Err(e) = tokio::fs::rename(&tmp, target).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(LibrarySyncError::Io(e));
    }
    fs_stats(target).await
}

async fn fs_stats(path: &Path) -> Result<(u64, u64), LibrarySyncError> {
    let meta = tokio::fs::metadata(path).await?;
    let size = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .map(system_time_to_secs)
        .unwrap_or_else(|| now_ms() / 1000);
    Ok((size, mtime))
}

fn device_manifest_path(remote_dir: &str) -> String {
    format!("{}/.vortex/manifest.json", remote_dir.trim_end_matches('/'))
}

async fn read_device_manifest(
    device: &str,
    remote_dir: &str,
) -> Result<Option<LibraryManifest>, LibrarySyncError> {
    let path = device_manifest_path(remote_dir);
    let cmd = format!(
        "[ -f {p} ] && cat {p} || true",
        p = adb::shell_escape(&path)
    );
    let out = adb::exec_shell(device, &cmd).await?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let manifest = serde_json::from_str::<LibraryManifest>(trimmed)
        .map_err(|e| LibrarySyncError::InvalidManifest(e.to_string()))?;
    Ok(Some(manifest))
}

async fn write_device_manifest(
    device: &str,
    remote_dir: &str,
    manifest: &LibraryManifest,
) -> Result<(), LibrarySyncError> {
    let dir = format!("{}/.vortex", remote_dir.trim_end_matches('/'));
    files::ensure_dir(device, &dir).await?;
    let tmp = std::env::temp_dir().join(format!(
        "vortexdl-manifest-{}-{}.json",
        std::process::id(),
        now_ms()
    ));
    let json = serde_json::to_string_pretty(manifest)?;
    std::fs::write(&tmp, json)?;
    let remote = device_manifest_path(remote_dir);
    let result = files::push_atomic(device, &tmp.to_string_lossy(), &remote).await;
    let _ = tokio::fs::remove_file(&tmp).await;
    result.map_err(LibrarySyncError::from)
}
