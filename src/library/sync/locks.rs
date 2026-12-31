use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use tokio::sync::{Mutex as AsyncMutex, MutexGuard, OwnedMutexGuard};

static DEVICE_LOCKS: LazyLock<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static GIT_LOCK: LazyLock<AsyncMutex<()>> = LazyLock::new(|| AsyncMutex::new(()));

pub(crate) async fn lock_device(device: &str) -> OwnedMutexGuard<()> {
    let lock = {
        let mut map = DEVICE_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(device.to_string())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    };
    lock.lock_owned().await
}

pub(crate) async fn lock_git() -> MutexGuard<'static, ()> {
    GIT_LOCK.lock().await
}
