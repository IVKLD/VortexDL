use std::{
    io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use tokio::fs;

use crate::infra::{now_nanos, now_secs, system_time_to_secs};

/// Centralized file system helpers for VortexDL.
/// Encapsulates safe file removal and metadata inspection.
pub struct FileService;

impl FileService {
    pub fn unique_temp_path(prefix: &str, suffix: &str) -> PathBuf {
        let nanos = now_nanos();
        std::env::temp_dir().join(format!("{prefix}-{}-{nanos}{suffix}", std::process::id()))
    }

    pub fn part_path(path: &Path) -> PathBuf {
        let mut part = path.as_os_str().to_os_string();
        part.push(".part");
        PathBuf::from(part)
    }

    pub async fn replace_file(tmp: &Path, target: &Path) -> io::Result<()> {
        if let Err(e) = fs::rename(tmp, target).await {
            let _ = Self::remove_file_if_exists(tmp).await;
            return Err(e);
        }
        Ok(())
    }

    pub async fn copy_atomic(source: &Path, target: &Path) -> io::Result<(u64, u64)> {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).await?;
        }
        let tmp = Self::part_path(target);
        if let Err(e) = fs::copy(source, &tmp).await {
            let _ = Self::remove_file_if_exists(&tmp).await;
            return Err(e);
        }
        Self::replace_file(&tmp, target).await?;
        Self::stats(target).await
    }
    /// Safely remove a file from disk if it exists, ignoring `NotFound` errors.
    pub async fn remove_file_if_exists(path: &Path) -> io::Result<()> {
        match fs::remove_file(path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Retrieve the modification time (mtime) of a file in seconds since UNIX epoch.
    pub async fn mtime_secs(path: &Path) -> Option<u64> {
        let meta = fs::metadata(path).await.ok()?;
        mtime_secs_from_metadata(&meta)
    }

    /// Retrieve the file size in bytes and modification time in seconds,
    /// falling back to the current time if the platform reports no mtime.
    pub async fn stats(path: &Path) -> io::Result<(u64, u64)> {
        let meta = fs::metadata(path).await?;
        let (size, mtime) = size_and_mtime(&meta);
        Ok((size, mtime.unwrap_or_else(now_secs)))
    }
}

/// Returns `(size, mtime)` from already-loaded metadata; `mtime` is `None` when
/// the platform cannot report a modification time.
pub fn size_and_mtime(metadata: &std::fs::Metadata) -> (u64, Option<u64>) {
    let mtime = metadata.modified().ok().map(system_time_to_secs);
    (metadata.len(), mtime)
}

fn mtime_secs_from_metadata(metadata: &std::fs::Metadata) -> Option<u64> {
    metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}
