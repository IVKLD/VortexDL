use std::{io, str::Utf8Error};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("adb binary not found in PATH")]
    NotAvailable,

    #[error("Sync already in progress")]
    AlreadyInProgress,

    #[error("ADB is disabled in settings. Please enable it in settings to sync.")]
    AdbDisabled,

    #[error("Failed to run adb {command}: {source}")]
    AdbSpawn {
        command: String,
        #[source]
        source: io::Error,
    },

    #[error("adb {command} failed: {stderr}")]
    AdbCommandFailed { command: String, stderr: String },

    #[error("Failed to connect to ADB server at {addr} after start-server: {source}")]
    AdbConnect {
        addr: String,
        #[source]
        source: io::Error,
    },

    #[error("ADB I/O error while trying to {operation}: {source}")]
    AdbIo {
        operation: &'static str,
        #[source]
        source: io::Error,
    },

    #[error("ADB server returned FAIL: {0}")]
    AdbServerFail(String),

    #[error("ADB server returned unexpected status: {0:?}")]
    AdbUnexpectedStatus([u8; 4]),

    #[error("ADB packet is not valid UTF-8: {0}")]
    AdbInvalidUtf8(#[from] Utf8Error),

    #[error("ADB packet length is not valid hex '{raw}': {source}")]
    AdbInvalidLength {
        raw: String,
        #[source]
        source: std::num::ParseIntError,
    },

    #[error("Failed to finalize {remote} on device: {output}")]
    FinalizeFailed { remote: String, output: String },

    #[error("Device configuration or remote music directory is not set")]
    NotConfigured,

    #[error(
        "No configured and enabled ADB player is connected. Connect a player and enable it in Settings → ADB."
    )]
    NoConnectedPlayer,

    #[error("Failed to push {failed} track(s) to the device")]
    PushFailed { failed: u64 },

    #[error(
        "Library synchronization failed: Library sync with {device_id} has {conflicts} unresolved conflict(s)"
    )]
    SyncConflicts { device_id: String, conflicts: usize },
}
