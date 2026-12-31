mod key;
mod known_hosts;
mod remote;
#[cfg(test)]
mod tests;

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use key::app_key_path;
pub use key::{app_key_info, generate_app_key};
pub use known_hosts::trust_host;
pub use remote::{git_remote_env, test_connection};
use sha2::{Digest, Sha256};

use crate::{infra::APP_DIR, library::sync::error::LibrarySyncError};

const DEFAULT_SSH_PORT: u16 = 22;

fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
}

fn ssh_dir() -> PathBuf {
    config_dir().join("ssh")
}

fn known_hosts_path() -> PathBuf {
    ssh_dir().join("known_hosts")
}

fn askpass_path() -> PathBuf {
    ssh_dir().join("git-askpass.sh")
}

fn ensure_ssh_dir() -> Result<(), LibrarySyncError> {
    let dir = ssh_dir();
    fs::create_dir_all(&dir)?;
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    Ok(())
}

fn key_parts(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.split_whitespace();
    let key_type = parts.next()?;
    let blob = parts.next()?;
    (!key_type.starts_with('#')).then_some((key_type, blob))
}

fn fingerprint_blob(blob_base64: &str) -> Result<String, LibrarySyncError> {
    let bytes = STANDARD
        .decode(blob_base64)
        .map_err(|e| LibrarySyncError::InvalidRemoteUrl(format!("invalid SSH key: {e}")))?;
    let digest = Sha256::digest(&bytes);
    Ok(format!("SHA256:{}", STANDARD_NO_PAD.encode(digest)))
}

fn fingerprint_public_line(line: &str) -> Result<String, LibrarySyncError> {
    let (_, blob) = key_parts(line).ok_or_else(|| {
        LibrarySyncError::InvalidRemoteUrl("invalid SSH public key file".to_string())
    })?;
    fingerprint_blob(blob)
}
