use std::path::Path;

use crate::{
    backup::{
        BackupAction, BackupError, BackupSnapshot, BackupTarget,
        backends::{HttpUrlBackend, LocalBackend, WebDavBackend},
        snapshot::SNAPSHOT_VERSION,
    },
    infra::db::{SettingsRepo, TrackCacheRepo},
};

pub struct BackupService;

impl BackupService {
    pub fn create_snapshot() -> Result<BackupSnapshot, BackupError> {
        let mut settings = SettingsRepo::get()?;
        settings.webdav.password.clear();

        let cached = TrackCacheRepo::get_all()?;
        let synced_ids = cached
            .into_iter()
            .filter(|(path, _)| Path::new(path).exists())
            .map(|(_, track)| track.metadata.id)
            .collect();

        Ok(BackupSnapshot {
            version: SNAPSHOT_VERSION,
            settings,
            synced_ids,
        })
    }

    pub fn apply_snapshot(mut snapshot: BackupSnapshot) -> Result<(), BackupError> {
        if snapshot.settings.webdav.password.is_empty() {
            let current = SettingsRepo::get()?;
            snapshot.settings.webdav.password = current.webdav.password;
        }

        SettingsRepo::update(&snapshot.settings)?;
        Ok(())
    }

    pub async fn execute_target(
        target: &BackupTarget,
        action: BackupAction,
    ) -> Result<(), BackupError> {
        match action {
            BackupAction::Export => {
                let snapshot = Self::create_snapshot()?;
                let json = serde_json::to_vec_pretty(&snapshot)?;
                tracing::debug!("Snapshot serialized ({} bytes)", json.len());

                match target {
                    BackupTarget::Local { path } => LocalBackend::new(path).upload(json).await,
                    BackupTarget::Url { .. } => Err(BackupError::UploadNotSupported),
                    BackupTarget::WebDav(webdav) => {
                        WebDavBackend::new(
                            webdav.base_url.as_str(),
                            webdav.remote_dir.to_string_lossy(),
                            &webdav.username,
                            &webdav.password,
                        )?
                        .upload(json)
                        .await
                    }
                }
            }
            BackupAction::Import => {
                let bytes = match target {
                    BackupTarget::Local { path } => LocalBackend::new(path).download().await?,
                    BackupTarget::Url { url } => {
                        HttpUrlBackend::new(url.as_str())?.download().await?
                    }
                    BackupTarget::WebDav(webdav) => {
                        WebDavBackend::new(
                            webdav.base_url.as_str(),
                            webdav.remote_dir.to_string_lossy(),
                            &webdav.username,
                            &webdav.password,
                        )?
                        .download()
                        .await?
                    }
                };
                tracing::debug!("Read {} bytes from backup", bytes.len());
                let snapshot: BackupSnapshot = serde_json::from_slice(&bytes)?;
                Self::apply_snapshot(snapshot)
            }
        }
    }
}
