use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::SystemTime,
};

use tokio::sync::RwLock;
use url::Url;

use crate::{
    domain::{AudioFormat, SourcePlatform, TrackMetadata},
    infra::{
        FileService,
        db::{CachedTrack, DeletedTrackRecord, StatsRepo, TrackCacheRepo},
        system_time_to_secs,
    },
    library::{
        Library, LibraryError, LibraryStats,
        metadata::{self, SaveTrackArgs},
        scanner::scan_directory,
        types::LibraryTrack,
    },
    settings::SettingsManager,
};

pub struct RegisterDownloadedTrackArgs {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub artwork_url: Option<Url>,
    pub source_url: Option<Url>,
    pub platform: SourcePlatform,
    pub artwork_data: Option<Vec<u8>>,
    pub size: u64,
}

#[derive(Clone)]
pub struct LibraryService {
    inner: Arc<RwLock<Library>>,
    settings: SettingsManager,
}

impl LibraryService {
    pub fn new(inner: Arc<RwLock<Library>>, settings: SettingsManager) -> Self {
        Self { inner, settings }
    }

    pub async fn reindex(&self) -> Result<usize, LibraryError> {
        let output_dir = self.settings.read().await.downloads.output_path.clone();
        let tracks = scan_directory(&output_dir).await?;
        let count = tracks.len();
        self.inner.write().await.update_tracks(tracks);
        Ok(count)
    }

    pub async fn get_track(&self, id: i64) -> Option<LibraryTrack> {
        self.inner.read().await.get_track(id).cloned()
    }

    pub async fn is_track_downloaded(&self, id: i64) -> bool {
        self.inner.read().await.is_track_downloaded(id)
    }

    pub async fn active_tracks(&self) -> Vec<LibraryTrack> {
        self.inner
            .read()
            .await
            .values()
            .filter(|t| !t.is_archived)
            .cloned()
            .collect()
    }

    /// Sorts tracks and maps only the selected slice, avoiding clones of tracks
    /// that are either dropped or converted directly into API records. `map` is
    /// invoked while holding the library read lock, so keep it lightweight.
    pub async fn map_tracks<T>(
        &self,
        sort: Option<&str>,
        order: Option<&str>,
        limit: Option<usize>,
        map: impl Fn(i64, &LibraryTrack) -> T,
    ) -> Vec<T> {
        let storage = self.inner.read().await;
        storage
            .sorted_tracks(sort, order, limit)
            .into_iter()
            .map(|(id, track)| map(id, track))
            .collect()
    }

    pub async fn get_stats(&self) -> LibraryStats {
        let storage = self.inner.read().await;
        let total_tracks = storage.values().filter(|t| !t.is_archived).count();
        let total_size: u64 = storage
            .values()
            .filter(|t| !t.is_archived)
            .map(|t| t.size)
            .sum();
        drop(storage);

        let persistent = tokio::task::spawn_blocking(|| StatsRepo::get().unwrap_or_default())
            .await
            .unwrap_or_default();

        let total_downloaded = persistent
            .total_downloaded
            .max(total_tracks as u64 + persistent.total_deleted);
        let total_downloaded_bytes = persistent
            .total_downloaded_bytes
            .max(total_size + persistent.total_deleted_bytes);

        LibraryStats {
            total_tracks,
            total_size,
            total_downloaded,
            total_downloaded_bytes,
            total_deleted: persistent.total_deleted,
            total_deleted_bytes: persistent.total_deleted_bytes,
            recent_deleted: persistent.deleted_history,
        }
    }

    pub async fn clear_deleted_stats(&self) -> Result<(), LibraryError> {
        tokio::task::spawn_blocking(StatsRepo::clear_deleted_history).await??;
        Ok(())
    }

    pub async fn remove_tracks(&self, ids: Vec<i64>) -> Result<Vec<LibraryTrack>, LibraryError> {
        let candidates: Vec<LibraryTrack> = {
            let storage = self.inner.read().await;
            let mut seen = HashSet::new();
            ids.iter()
                .filter(|id| seen.insert(**id))
                .filter_map(|id| storage.get_track(*id).cloned())
                .collect()
        };
        if candidates.is_empty() {
            return Ok(Vec::new());
        }

        let mut removed = Vec::with_capacity(candidates.len());
        for track in candidates {
            if let Err(e) = FileService::remove_file_if_exists(&track.path).await {
                tracing::error!("Failed to remove track file {}: {e}", track.path.display());
                return Err(LibraryError::Io(e));
            }
            removed.push(track);
        }
        let removed_ids: Vec<i64> = removed.iter().map(|t| t.metadata.id).collect();
        self.inner.write().await.remove_tracks(&removed_ids);

        let mut to_remove_cache = HashSet::new();
        let now = system_time_to_secs(SystemTime::now());
        let mut audit_records = Vec::with_capacity(removed.len());
        for track in &removed {
            to_remove_cache.insert(track.path.to_string_lossy().into_owned());
            audit_records.push(DeletedTrackRecord {
                id: track.metadata.id,
                title: track.metadata.title.clone(),
                artist: track.metadata.artist.clone(),
                format: AudioFormat::from_path(&track.path).to_string(),
                size: track.size,
                deleted_at: now,
            });
        }
        tokio::task::spawn_blocking(move || -> Result<(), LibraryError> {
            TrackCacheRepo::update_batch(&HashMap::new(), &to_remove_cache)?;
            StatsRepo::record_deleted_tracks(&audit_records)?;
            Ok(())
        })
        .await??;
        Ok(removed)
    }

    pub async fn register_downloaded_track(
        &self,
        args: RegisterDownloadedTrackArgs,
    ) -> Result<TrackMetadata, LibraryError> {
        let now = system_time_to_secs(SystemTime::now());
        let mtime = FileService::mtime_secs(&args.path).await.unwrap_or(now);

        let metadata = TrackMetadata {
            id: args.id,
            title: args.title.clone(),
            artist: args.artist.clone(),
            artwork_url: args.artwork_url.as_ref().map(|u| u.to_string()),
            source_url: args.source_url.as_ref().map(|u| u.to_string()),
            platform: args.platform,
        };

        let path_str = args.path.to_string_lossy().into_owned();
        let file_path = args.path.clone();
        let track_id_str = args.id.to_string();
        let track_title = args.title;
        let track_artist = args.artist;
        let artwork_url = args.artwork_url;
        let source_url = args.source_url;
        let platform = args.platform;
        let artwork_data = args.artwork_data;
        let metadata_clone = metadata.clone();
        let size = args.size;

        tokio::task::spawn_blocking(move || -> Result<(), LibraryError> {
            metadata::save_track_info(SaveTrackArgs {
                path: &file_path,
                sc_id: &track_id_str,
                title: &track_title,
                artist: &track_artist,
                artwork_url: artwork_url.as_ref(),
                source_url: source_url.as_ref(),
                platform,
                artwork_data,
            })?;

            let mut to_update = HashMap::new();
            to_update.insert(
                path_str,
                CachedTrack {
                    metadata: metadata_clone,
                    created_at: now,
                    size,
                    mtime,
                },
            );
            TrackCacheRepo::update_batch(&to_update, &HashSet::new())?;
            StatsRepo::record_download(size)?;
            Ok(())
        })
        .await??;

        self.inner.write().await.update_track(
            args.id,
            LibraryTrack {
                path: args.path,
                metadata: metadata.clone(),
                created_at: now,
                size: args.size,
                mtime,
                is_archived: false,
            },
        );

        Ok(metadata)
    }
}
