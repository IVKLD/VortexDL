use std::path::Path;

use crate::{
    backup::{
        BackupAction, BackupError, BackupSnapshot, BackupTarget,
        backends::{HttpUrlBackend, LocalBackend, WebDavBackend},
        snapshot::SNAPSHOT_VERSION,
    },
    infra::db::TrackCacheRepo,
    settings::SettingsManager,
};

pub struct BackupService;

fn fill_if_empty(target: &mut String, source: &str) {
    if target.is_empty() {
        target.push_str(source);
    }
}

impl BackupService {
    pub async fn create_snapshot(
        settings_manager: &SettingsManager,
    ) -> Result<BackupSnapshot, BackupError> {
        let mut settings = settings_manager.read().await.clone();
        settings.webdav.password.clear();
        settings.library_sync.password.clear();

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

    pub async fn apply_snapshot(
        mut snapshot: BackupSnapshot,
        settings_manager: &SettingsManager,
        target: &BackupTarget,
    ) -> Result<(), BackupError> {
        let current = settings_manager.read().await.clone();
        fill_if_empty(
            &mut snapshot.settings.webdav.password,
            &current.webdav.password,
        );
        fill_if_empty(
            &mut snapshot.settings.library_sync.password,
            &current.library_sync.password,
        );

        if let BackupTarget::WebDav(cfg) = target {
            fill_if_empty(
                &mut snapshot.settings.webdav.base_url,
                cfg.base_url.as_str(),
            );
            let remote_dir = cfg.remote_dir.to_string_lossy();
            fill_if_empty(&mut snapshot.settings.webdav.remote_dir, &remote_dir);
            fill_if_empty(&mut snapshot.settings.webdav.username, &cfg.username);
            fill_if_empty(&mut snapshot.settings.webdav.password, &cfg.password);
        }

        settings_manager.update(snapshot.settings).await?;
        Ok(())
    }

    pub async fn execute_target(
        settings_manager: &SettingsManager,
        target: &BackupTarget,
        action: BackupAction,
    ) -> Result<(), BackupError> {
        match action {
            BackupAction::Export => {
                let snapshot = Self::create_snapshot(settings_manager).await?;
                let json = serde_json::to_vec_pretty(&snapshot)?;
                tracing::debug!("Snapshot serialized ({} bytes)", json.len());

                match target {
                    BackupTarget::Local { path } => LocalBackend::new(path).upload(json).await,
                    BackupTarget::Url { .. } => Err(BackupError::UploadNotSupported),
                    BackupTarget::WebDav(webdav) => {
                        WebDavBackend::from_config(webdav)?.upload(json).await
                    }
                }
            }
            BackupAction::Import => {
                let bytes = match target {
                    BackupTarget::Local { path } => LocalBackend::new(path).download().await?,
                    BackupTarget::Url { url, token } => {
                        HttpUrlBackend::new(url.as_str(), token.as_deref())?
                            .download()
                            .await?
                    }
                    BackupTarget::WebDav(webdav) => {
                        WebDavBackend::from_config(webdav)?.download().await?
                    }
                };
                tracing::debug!("Read {} bytes from backup", bytes.len());
                let snapshot: BackupSnapshot = serde_json::from_slice(&bytes)?;
                Self::apply_snapshot(snapshot, settings_manager, target).await
            }
        }
    }
}
