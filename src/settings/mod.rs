mod error;
mod manager;
mod types;

pub use error::SettingsError;
pub use manager::SettingsManager;
pub use types::{
    AdbDeviceSettings, AdbSettings, DownloadSettings, LibrarySyncSettings, NetworkSettings,
    SoundcloudSettings, SystemSettings, UserSettings, WebDavSettings,
};
