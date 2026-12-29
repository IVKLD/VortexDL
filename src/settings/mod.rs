pub mod error;
pub mod manager;
pub mod types;

pub use error::SettingsError;
pub use manager::SettingsManager;
pub use types::{
    AdbDeviceSettings, AdbSettings, DownloadSettings, LibrarySyncSettings, NetworkSettings,
    SoundcloudSettings, SystemSettings, UserSettings, WebDavSettings,
};
