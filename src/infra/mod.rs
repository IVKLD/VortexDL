mod audio_verify;
pub mod db;
mod error;
mod events;
mod fs;
mod hostname;
pub mod net;
mod shell;

pub use audio_verify::verify_audio_file;
pub use error::{AudioVerifyError, DbError, DbInitError};
pub use events::EventBus;
pub use fs::{FileService, size_and_mtime};
pub use hostname::hostname_or;
pub use shell::shell_quote;

pub const APP_DIR: &str = "vortex-dl";
pub const DB_NAME: &str = "vortex.redb";

pub fn default_output_path() -> String {
    dirs::home_dir()
        .map(|h| h.join("Downloads").to_string_lossy().into_owned())
        .unwrap_or_else(|| "./downloads".to_string())
}

pub fn init_logging() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
}

pub fn system_time_to_secs(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn now_secs() -> u64 {
    system_time_to_secs(std::time::SystemTime::now())
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

pub trait MutexExt<T> {
    fn lock_unpoisoned(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> MutexExt<T> for std::sync::Mutex<T> {
    #[inline]
    fn lock_unpoisoned(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}
