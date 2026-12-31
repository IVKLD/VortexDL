use std::sync::Arc;

use tokio::sync::{RwLock, RwLockReadGuard, watch};

use crate::{
    infra::db,
    settings::{error::SettingsError, types::UserSettings},
};

#[derive(Clone)]
pub struct SettingsManager {
    inner: Arc<RwLock<UserSettings>>,
    change_tx: Arc<watch::Sender<()>>,
}

impl SettingsManager {
    pub fn new(initial: UserSettings) -> Self {
        let (change_tx, _) = watch::channel(());
        Self {
            inner: Arc::new(RwLock::new(initial)),
            change_tx: Arc::new(change_tx),
        }
    }

    pub async fn read(&self) -> RwLockReadGuard<'_, UserSettings> {
        self.inner.read().await
    }

    pub fn get_proxy_url_sync(&self) -> Option<String> {
        self.inner
            .try_read()
            .ok()
            .and_then(|s| s.network.get_proxy_url().map(String::from))
    }

    pub async fn update(&self, new_settings: UserSettings) -> Result<(), SettingsError> {
        validate_settings(&new_settings)?;
        db::SettingsRepo::update(&new_settings)?;
        *self.inner.write().await = new_settings;
        let _ = self.change_tx.send(());
        Ok(())
    }

    pub fn subscribe_changes(&self) -> watch::Receiver<()> {
        self.change_tx.subscribe()
    }
}

fn validate_settings(settings: &UserSettings) -> Result<(), SettingsError> {
    if settings.downloads.max_concurrent < 1 {
        return Err(SettingsError::Validation(
            "downloads.maxConcurrent must be at least 1".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_zero_max_concurrent() {
        let manager = SettingsManager::new(UserSettings::default());
        let mut settings = UserSettings::default();
        settings.downloads.max_concurrent = 0;

        let err = manager.update(settings).await.expect_err("must reject");
        assert!(
            matches!(err, SettingsError::Validation(message) if message.contains("maxConcurrent"))
        );
    }
}
